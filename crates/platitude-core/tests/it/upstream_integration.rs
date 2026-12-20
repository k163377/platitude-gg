//! What a branch follows: the tracking branch a checkout of a remote ref
//! creates, the upstream a move onto a remote ref leaves alone, and the
//! upstream written for a branch, push or no push. git's own rules around
//! an upstream are in [`periodic`].

// Test scaffolding may panic; `allow-*-in-tests` only covers `#[test]` fns.
#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use crate::support::exec::env;
use crate::support::push::{row, row_spec};
use crate::support::remote::{far, moved_over_there, origin_and_clone};
use crate::support::session::opened;
use crate::support::{TestRepo, oid};
use platitude_core::branch::{self, CheckoutTarget, OverWork};
use platitude_core::remote::{self, PushForce, PushStanding};
use platitude_core::session::RemoteWrite;

/// A `file://` remote answers instantly; the budget just has to exist.
const NET: std::time::Duration = remote::DEFAULT_NETWORK_TIMEOUT;

/// What `%(upstream)` prints for a local branch — the spelling the refs
/// listing carries (`RefEntry::upstream`) and joins the delete's
/// reference point on; `None` where nothing is configured.
fn upstream_of(repo: &mut TestRepo, branch: &str) -> Option<String> {
    let printed = repo.git(&[
        "for-each-ref",
        "--format=%(upstream)",
        &format!("refs/heads/{branch}"),
    ]);
    (!printed.is_empty()).then_some(printed)
}

/// Keys git cannot follow to an upstream — a remote no configuration
/// names, a merge with no remote beside it — list neither an upstream nor
/// the keys (`refs::REFS_FORMAT_ARG`): the row asks where the branch goes
/// and its press sends nothing, as for a branch that tracks nothing.
#[tokio::test(flavor = "multi_thread")]
async fn keys_that_lead_to_no_upstream_leave_the_row_asking() {
    let (_origin, mut repo) = origin_and_clone();
    repo.git(&["branch", "lost", "main"]);
    repo.git(&["config", "branch.lost.remote", "nowhere"]);
    repo.git(&["config", "branch.lost.merge", "refs/heads/main"]);
    repo.git(&["branch", "half", "main"]);
    repo.git(&["config", "branch.half.merge", "refs/heads/main"]);
    let (exec, cancel) = env();
    let listed = platitude_core::refs::load(&exec, &repo.path, &cancel)
        .await
        .expect("the listing");
    for name in ["lost", "half"] {
        let entry = listed
            .iter()
            .find(|entry| entry.short == name)
            .expect("listed");
        assert_eq!(
            (
                entry.upstream.as_deref(),
                entry.tracks.as_deref(),
                entry.merge.as_deref()
            ),
            (None, None, None),
            "{name}"
        );
    }

    let (sink, session) = opened(&repo).await;
    for name in ["lost", "half"] {
        assert_eq!(
            row(&sink, name).await.standing,
            PushStanding::Publish,
            "{name}"
        );
        assert_eq!(row_spec(&sink, name, PushForce::None).await, None, "{name}");
    }
    session.close_and_wait().await;
}

/// An upstream fetched outside the remote branches
/// (`+refs/heads/*:refs/mirror/origin/*`): git counts against it and
/// names it by its own short name, the listing has no remote row for it,
/// and the bare lease is to that ref — what the toolbar's overwrite goes
/// by where no commit of the far side is on screen
/// (`remote::PushForce::WithTrackingLease`).
#[tokio::test]
async fn an_upstream_fetched_outside_the_remote_branches_is_counted_unlisted_and_leased_by_git() {
    let (mut origin, mut clone) = origin_and_clone();
    clone.git(&[
        "config",
        "remote.origin.fetch",
        "+refs/heads/*:refs/mirror/origin/*",
    ]);
    clone.git(&["update-ref", "-d", "refs/remotes/origin/main"]);
    clone.git(&["config", "branch.main.remote", "origin"]);
    clone.git(&["config", "branch.main.merge", "refs/heads/main"]);
    // Both sides move, and the fetch brings theirs under the mirror ref.
    moved_over_there(&origin, "main", "theirs.txt", "theirs");
    clone.commit_file("ours.txt", "ours\n", "ours");
    clone.git(&["fetch", "origin"]);
    let (exec, cancel) = env();

    let status = platitude_core::status::load(&exec, &clone.path, &cancel)
        .await
        .expect("status");
    assert_eq!(status.upstream.as_deref(), Some("mirror/origin/main"));
    assert_eq!(
        status.upstream_counts,
        Some(platitude_core::AheadBehind {
            ahead: 1,
            behind: 1
        })
    );
    let listed = platitude_core::refs::load(&exec, &clone.path, &cancel)
        .await
        .expect("refs");
    assert!(
        listed
            .iter()
            .all(|entry| entry.kind != platitude_core::refs::RefNamespace::RemoteBranch),
        "no remote row for the mirror ref: {listed:#?}"
    );

    let spec = crate::support::push::spec_now(
        &exec,
        &clone.path,
        "main",
        "origin",
        PushForce::WithTrackingLease,
        &cancel,
    )
    .await
    .expect("a plan");
    assert_eq!(spec.target, far("origin", "main"));
    remote::push(&exec, &clone.path, &spec, NET, &cancel)
        .await
        .expect("the lease is to the mirror ref, which the remote still stands on");
    assert_eq!(
        origin.git(&["rev-parse", "main"]),
        clone.git(&["rev-parse", "HEAD"])
    );
}

/// A local branch made at a remote-tracking ref's commit must track it once
/// set to, so the sidebar badge and push defaults are right from the first
/// checkout (`TreeWrite::Checkout` sets it right after the move).
#[tokio::test]
async fn checkout_of_a_remote_branch_creates_a_tracking_branch() {
    let mut origin = TestRepo::init();
    origin.commit_file("a.txt", "one\n", "root");
    origin.git(&["checkout", "-b", "published"]);
    origin.commit_file("b.txt", "two\n", "published work");
    origin.git(&["checkout", "main"]);

    let mut clone = TestRepo::init();
    let url = origin.file_url();
    clone.git(&["remote", "add", "origin", &url]);
    clone.git(&["fetch", "origin"]);
    let (exec, cancel) = env();
    let reading = remote::TrackingRef::listed("origin/published");
    let at = platitude_core::Oid::from_hex_str(&clone.git(&["rev-parse", reading.as_str()]))
        .expect("an object name");

    branch::checkout(
        &exec,
        &clone.path,
        &CheckoutTarget::Create {
            local: "published".into(),
            at,
            reading: reading.clone(),
        },
        OverWork::Refused,
        &cancel,
    )
    .await
    .expect("made at the commit");
    assert_eq!(
        branch::track(&exec, &clone.path, "published", &reading, &cancel)
            .await
            .expect("track"),
        branch::Tracking::Set
    );

    assert_eq!(
        clone.git(&["rev-parse", "--abbrev-ref", "HEAD"]),
        "published"
    );
    assert_eq!(
        clone.git(&["rev-parse", "--abbrev-ref", "HEAD@{upstream}"]),
        "origin/published"
    );
}

/// Moving a branch says nothing about what it reads, so the move onto a
/// remote branch's commit must not re-point it
/// (`branch::CheckoutTarget::ForceCreate`).
#[tokio::test]
async fn moving_a_branch_onto_a_remote_ref_leaves_its_upstream_alone() {
    let mut origin = TestRepo::init();
    origin.commit_file("a.txt", "one\n", "root");
    origin.git(&["checkout", "-b", "topic"]);
    origin.commit_file("b.txt", "two\n", "what the remote has");
    origin.git(&["checkout", "main"]);
    origin.commit_file("c.txt", "three\n", "where the branch is moved to");

    let mut clone = TestRepo::init();
    let url = origin.file_url();
    clone.git(&["remote", "add", "origin", &url]);
    clone.git(&["fetch", "origin"]);
    clone.git(&["checkout", "-b", "topic", "origin/topic"]);
    let there = oid(&clone.git(&["rev-parse", "origin/main"]));
    let (exec, cancel) = env();

    assert_eq!(
        upstream_of(&mut clone, "topic").as_deref(),
        Some("refs/remotes/origin/topic"),
        "the branch reads its own remote before the move"
    );

    branch::checkout(
        &exec,
        &clone.path,
        &CheckoutTarget::ForceCreate {
            local: "topic".into(),
            start: there,
        },
        OverWork::Refused,
        &cancel,
    )
    .await
    .expect("force-create");

    assert_eq!(
        clone.git(&["rev-parse", "HEAD"]),
        there.to_hex(),
        "the branch stands where it was moved"
    );
    assert_eq!(
        upstream_of(&mut clone, "topic").as_deref(),
        Some("refs/remotes/origin/topic"),
        "and still reads what it read before"
    );
}

/// `--set-upstream-to` must get the full remote-tracking refname: a local
/// branch named like the shorthand makes it ambiguous, and git refuses the
/// whole command. Pinned with that collision in place — the only shape the
/// two spellings disagree on.
#[tokio::test]
async fn the_upstream_is_named_by_the_one_spelling_that_reads_one_way() {
    let mut origin = TestRepo::init();
    origin.commit_file("a.txt", "one\n", "root");
    origin.git(&["branch", "feature/x"]);

    let mut clone = TestRepo::init();
    let url = origin.file_url();
    clone.git(&["remote", "add", "origin", &url]);
    clone.git(&["fetch", "origin"]);
    clone.git(&["checkout", "-b", "topic", "origin/main"]);
    clone.git(&["branch", "origin/feature/x", "origin/main"]);
    let (exec, cancel) = env();

    branch::set_upstream(
        &exec,
        &clone.path,
        "topic",
        &far("origin", "feature/x"),
        &cancel,
    )
    .await
    .expect("set upstream");
    assert_eq!(
        upstream_of(&mut clone, "topic").as_deref(),
        Some("refs/remotes/origin/feature/x"),
        "the remote branch, not the local one wearing its name"
    );
    clone.git_expect_failure(&["branch", "--set-upstream-to=origin/feature/x", "topic"]);
}

/// A name with no tracking ref here is recorded all the same — git's own
/// command refuses it, so the two keys are written directly
/// (`UpstreamFlow.targetIsThere`; `branch::set_upstream`).
///
/// End to end, because the halves prove nothing apart: the keys, `[gone]`
/// until the far side exists, the push planned off them, and the counts
/// starting once it lands.
#[tokio::test]
async fn an_upstream_the_next_push_has_to_make_is_recorded_all_the_same() {
    let mut origin = TestRepo::init();
    origin.commit_file("a.txt", "one\n", "root");

    let mut clone = TestRepo::init();
    let url = origin.file_url();
    clone.git(&["remote", "add", "origin", &url]);
    clone.git(&["fetch", "origin"]);
    clone.git(&["checkout", "-b", "topic", "origin/main"]);
    clone.commit_file("b.txt", "two\n", "work of our own");
    let (exec, cancel) = env();
    // The refusal this stands in for, from git's own command.
    clone.git_expect_failure(&[
        "branch",
        "--set-upstream-to=refs/remotes/origin/brand-new",
        "topic",
    ]);

    branch::set_upstream(
        &exec,
        &clone.path,
        "topic",
        &far("origin", "brand-new"),
        &cancel,
    )
    .await
    .expect("a name not here is still an answer");

    assert_eq!(
        upstream_of(&mut clone, "topic").as_deref(),
        Some("refs/remotes/origin/brand-new"),
        "the pair git writes for a fetched name, written for one that is not"
    );
    assert_eq!(
        track_of(&mut clone, "topic"),
        "[gone]",
        "nothing here answers to the name until the push makes it"
    );

    let plan = crate::support::push::spec_now(
        &exec,
        &clone.path,
        "topic",
        "origin",
        PushForce::None,
        &cancel,
    )
    .await
    .expect("a plan off the keys just written");
    assert_eq!(
        plan.target,
        far("origin", "brand-new"),
        "the push goes where the branch says it belongs"
    );
    remote::push(&exec, &clone.path, &plan, NET, &cancel)
        .await
        .expect("the push makes the far side of it");

    assert_eq!(
        origin.git(&["rev-parse", "--abbrev-ref", "brand-new"]),
        "brand-new",
        "made over there under the name that was answered with"
    );
    assert_eq!(
        track_of(&mut clone, "topic"),
        "",
        "and the counts start speaking, level"
    );
}

/// A refused push still leaves the upstream written — why
/// `RemoteWrite::PointUpstreamAndPush` writes the pair first rather
/// than use `push --set-upstream`, which records it only on a push that
/// landed (デザイン規約 §手元の改名の後のリモート). The remote is a path to
/// nothing: no network (実装計画 §10).
#[tokio::test(flavor = "multi_thread")]
async fn a_push_the_far_side_turns_down_still_leaves_the_upstream_written() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    let nowhere = repo.path.join("nowhere");
    repo.git(&["remote", "add", "origin", &nowhere.display().to_string()]);

    // git's own pair, for contrast.
    repo.git_expect_failure(&["push", "--set-upstream", "origin", "main"]);
    assert_eq!(
        upstream_of(&mut repo, "main"),
        None,
        "git records the pair only on a push that landed"
    );

    let (sink, session) = crate::support::session::opened(&repo).await;
    session
        .submit(RemoteWrite::PointUpstreamAndPush {
            branch: "main".into(),
            target: far("origin", "main-renamed"),
        })
        .expect("accepted");
    let error = sink
        .wait_for("WriteFinished", |evs| {
            evs.iter().find_map(|e| match e {
                platitude_core::session::SessionEvent::WriteFinished { error, .. } => {
                    Some(error.clone())
                }
                _ => None,
            })
        })
        .await;
    assert!(error.is_some(), "the push had nowhere to go");

    assert_eq!(
        upstream_of(&mut repo, "main").as_deref(),
        Some("refs/remotes/origin/main-renamed"),
        "and the branch is already measured against the name the push was to make"
    );
    session.close_and_wait().await;
}

/// What `%(upstream:track)` prints for a local branch: `[gone]` where
/// the upstream it names is not here, and empty where the two are level
/// (`refs::parse_track`).
fn track_of(repo: &mut TestRepo, branch: &str) -> String {
    repo.git(&[
        "for-each-ref",
        "--format=%(upstream:track)",
        &format!("refs/heads/{branch}"),
    ])
}

/// What the pre-merge run leaves out: git's own rules around an upstream —
/// what `branch --delete` measures "merged" against, and that a branch
/// another worktree holds still takes an upstream. The reads of ours
/// they meet are held pre-merge (`is_merged_into`'s two answers in
/// `branch_integration::unmerged_branch_needs_the_forced_delete` and
/// `session_integration::query`, `set_upstream`'s command line above).
mod periodic {
    use super::*;

    /// `branch --delete` measures "merged" against the configured upstream
    /// where there is one, HEAD otherwise: a branch merged into HEAD but
    /// ahead of its upstream is refused (the delete row's early `-D` rides
    /// on this).
    #[tokio::test]
    #[ignore = "what git measures a delete against: not worth the pre-merge run"]
    async fn the_upstream_is_the_delete_reference_point() {
        let mut origin = TestRepo::init();
        origin.commit_file("a.txt", "one\n", "root");

        let mut clone = TestRepo::init();
        let url = origin.file_url();
        clone.git(&["remote", "add", "origin", &url]);
        clone.git(&["fetch", "origin"]);
        clone.git(&["checkout", "-b", "topic", "origin/main"]);
        clone.commit_file("b.txt", "two\n", "ahead of the upstream");
        clone.git(&["checkout", "-b", "keeper"]);
        let (exec, cancel) = env();

        assert_eq!(
            upstream_of(&mut clone, "topic").as_deref(),
            Some("refs/remotes/origin/main"),
            "the configured upstream comes back as the full refname"
        );
        assert_eq!(
            upstream_of(&mut clone, "keeper"),
            None,
            "a branch started from a local commit has none"
        );

        assert!(
            branch::is_merged_into(&exec, &clone.path, "refs/heads/topic", "HEAD", &cancel)
                .await
                .expect("merge check"),
            "HEAD stands on the same commit"
        );
        assert!(
            !branch::is_merged_into(
                &exec,
                &clone.path,
                "refs/heads/topic",
                "refs/remotes/origin/main",
                &cancel
            )
            .await
            .expect("merge check"),
            "the upstream does not reach the new commit, which is the measure git refuses over"
        );
        let err = branch::delete(&exec, &clone.path, "topic", false, &cancel)
            .await
            .expect_err("refused over the upstream while HEAD stands on the tip");
        assert!(err.to_string().contains("not fully merged"), "{err}");
    }

    /// An upstream that is a local branch (`remote = .`): `%(upstream)`
    /// spells it `refs/heads/…`, the key the listing joins on
    /// (`BranchItem::upstream_oid`), and git measures the delete against it
    /// just the same (what it prints about HEAD is only a warning).
    #[tokio::test]
    #[ignore = "what git measures a delete against: not worth the pre-merge run"]
    async fn a_local_upstream_is_the_reference_point_too() {
        let mut repo = TestRepo::init();
        let root = repo.commit_file_id("a.txt", "one\n", "root");
        repo.git(&["checkout", "-b", "topic"]);
        repo.commit_file("b.txt", "two\n", "topic work");
        repo.git(&["checkout", "main"]);
        repo.git(&["merge", "--ff-only", "topic"]);
        repo.git(&["branch", "--set-upstream-to=main", "topic"]);
        repo.git(&["checkout", "-b", "elsewhere", &root]);
        let (exec, cancel) = env();

        assert_eq!(
            upstream_of(&mut repo, "topic").as_deref(),
            Some("refs/heads/main"),
            "a local upstream comes back under refs/heads/, the key the listing holds it by"
        );
        assert!(
            !branch::is_merged_into(&exec, &repo.path, "refs/heads/topic", "HEAD", &cancel)
                .await
                .expect("merge check"),
            "HEAD stands on the root and does not reach the tip"
        );
        branch::delete(&exec, &repo.path, "topic", false, &cancel)
            .await
            .expect("the tip is on its upstream, which is the measure");
        assert!(!repo.git(&["branch", "--list", "topic"]).contains("topic"));
    }

    /// An upstream that names nothing is still configured (`%(upstream)`
    /// prints the name) but is not the measure: git falls back to HEAD, and
    /// so does the listing join, which looks the name up.
    #[tokio::test]
    #[ignore = "what git measures a delete against: not worth the pre-merge run"]
    async fn an_upstream_that_names_nothing_leaves_head_as_the_reference_point() {
        let mut repo = TestRepo::init();
        let root = repo.commit_file_id("a.txt", "one\n", "root");
        repo.commit_file("b.txt", "two\n", "later work");
        repo.git(&["branch", "topic", "main"]);
        repo.git(&["branch", "helper", "main"]);
        repo.git(&["branch", "--set-upstream-to=helper", "topic"]);
        repo.git(&["branch", "-D", "helper"]);
        repo.git(&["checkout", "-b", "elsewhere", &root]);
        let (exec, cancel) = env();

        assert_eq!(
            upstream_of(&mut repo, "topic").as_deref(),
            Some("refs/heads/helper"),
            "the configuration outlives the branch it named"
        );
        let err = branch::delete(&exec, &repo.path, "topic", false, &cancel)
            .await
            .expect_err("HEAD is the measure once the upstream resolves to nothing");
        assert!(err.to_string().contains("not fully merged"), "{err}");

        repo.git(&["checkout", "main"]);
        branch::delete(&exec, &repo.path, "topic", false, &cancel)
            .await
            .expect("HEAD reaches the tip now");
        assert!(!repo.git(&["branch", "--list", "topic"]).contains("topic"));
    }

    /// A branch another worktree has checked out still takes an
    /// upstream, though its delete is refused; which rows that leaves is
    /// the menu type's answer (`menu::Row::SetUpstream`).
    #[tokio::test]
    #[ignore = "git letting a held branch take an upstream: not worth the pre-merge run"]
    async fn a_branch_another_worktree_holds_still_takes_an_upstream() {
        let mut origin = TestRepo::init();
        origin.commit_file("a.txt", "one\n", "root");

        let mut clone = TestRepo::init();
        let url = origin.file_url();
        clone.git(&["remote", "add", "origin", &url]);
        clone.git(&["fetch", "origin"]);
        clone.git(&["branch", "topic", "origin/main"]);
        let held = clone.path.join("held");
        let held_arg = held.to_string_lossy().to_string();
        clone.git(&["worktree", "add", &held_arg, "topic"]);
        let (exec, cancel) = env();

        branch::set_upstream(&exec, &clone.path, "topic", &far("origin", "main"), &cancel)
            .await
            .expect("the other worktree is no refusal here");
        assert_eq!(
            upstream_of(&mut clone, "topic").as_deref(),
            Some("refs/remotes/origin/main")
        );
    }
}
