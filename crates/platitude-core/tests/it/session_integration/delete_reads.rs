//! What a delete reads behind itself: the refs and the graph. Not the tree,
//! the stash list or the worktrees, which no delete reaches — unless
//! the name was what HEAD is measured against (`AfterWrite::Name`).

use std::sync::Arc;

use platitude_core::session::{Recording, SessionEvent};

use crate::support::TestRepo;
use crate::support::oid;
use crate::support::remote::{origin_and_clone, row};
use crate::support::session::{CaptureSink, opened, scenario, write_settled};
use platitude_core::session::{NameWrite, RemoteWrite, TreeWrite};

fn times(commands: &[String], needle: &str) -> usize {
    commands.iter().filter(|c| c.contains(needle)).count()
}

/// The newest status reading the session published.
fn last_status(sink: &CaptureSink) -> std::sync::Arc<platitude_core::status::WorktreeStatus> {
    sink.events
        .lock()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match e {
            SessionEvent::StatusLoaded { status, .. } => Some(status.clone()),
            _ => None,
        })
        .expect("the opening read the status")
}

/// Both flags, and every read behind them counted: the refs once, the walk
/// once with the stash list it walks with, and nothing else. Ahead of the
/// delete, the write's own read of where the branch stands
/// (`writes::held`).
///
/// `branch --delete` rewrites `.git/config` whether or not the branch had a
/// section there, and the rewrite is the delete's own
/// (`RepoSession::own_config_rewrite`): the first delete reads no remotes.
/// The second does, for the ref the first one moved (`publish_refs`).
#[tokio::test(flavor = "multi_thread")]
async fn a_branch_delete_reads_the_refs_and_the_graph_and_nothing_else() {
    let (mut repo, _head) = scenario();
    repo.git(&["switch", "-c", "unmerged"]);
    repo.commit_file("u.txt", "u\n", "unmerged work");
    repo.git(&["switch", "main"]);
    let (sink, session) = opened(&repo).await;
    sink.opened_graph(&session, 6).await;
    session.set_recording(Recording::WithBackground);

    for (name, force) in [("side", false), ("unmerged", true)] {
        let from = sink.events.lock().unwrap().len();
        let id = session
            .submit(NameWrite::DeleteBranch {
                at: crate::support::seen::at(&session, &format!("refs/heads/{}", name)),
                name: name.into(),
                force,
            })
            .map(|asked| asked.id)
            .expect("accepted");
        assert_eq!(
            write_settled(&sink, id).await,
            [],
            "every read behind the delete of {name} landed"
        );
        let ran = sink.commands_since(from);
        for (needle, expected) in [
            // `status --branch` carries the word too.
            ("git branch ", 1),
            ("for-each-ref '--format=%(refname)%00%(refname:short)", 1),
            ("for-each-ref", 2),
            ("log -z", 1),
            ("stash list", 1),
            ("status", 0),
            ("rev-parse --absolute-git-dir", 0),
            ("worktree list", 0),
        ] {
            assert_eq!(
                times(&ran, needle),
                expected,
                "`{needle}` behind the delete of {name}: {ran:#?}"
            );
        }
        if name == "side" {
            // The remotes' listing; the delete's own read of the branch's
            // upstream, for the discard record, is the write's.
            assert_eq!(times(&ran, "^remote"), 0, "{ran:#?}");
        }
    }
    session.close_and_wait().await;
}

/// Under `remote = .` HEAD is measured against a branch here: deleting it
/// takes the `# branch.ab` line away, and the status says so at once.
#[tokio::test(flavor = "multi_thread")]
async fn deleting_the_branch_head_is_measured_against_reads_the_status_again() {
    let (mut repo, _head) = scenario();
    repo.git(&["branch", "base", "HEAD~1"]);
    repo.git(&["branch", "--set-upstream-to=base"]);
    let (sink, session) = opened(&repo).await;
    sink.opened_graph(&session, 5).await;
    assert!(
        last_status(&sink).upstream_counts.is_some(),
        "the fixture measures main against base"
    );
    session.set_recording(Recording::WithBackground);

    let from = sink.events.lock().unwrap().len();
    let id = session
        .submit(NameWrite::DeleteBranch {
            at: crate::support::seen::at(&session, "refs/heads/base"),
            name: "base".into(),
            force: true,
        })
        .map(|asked| asked.id)
        .expect("accepted");
    assert_eq!(write_settled(&sink, id).await, []);

    let ran = sink.commands_since(from);
    assert_eq!(times(&ran, "status"), 1, "{ran:#?}");
    assert!(
        last_status(&sink).upstream_counts.is_none(),
        "the status behind the delete no longer counts against base"
    );
    session.close_and_wait().await;
}

/// A remote branch is the same question: HEAD's own upstream is read for,
/// any other is not.
#[tokio::test(flavor = "multi_thread")]
async fn a_remote_branch_delete_reads_the_status_only_for_heads_upstream() {
    let (_bare, mut work) = origin_and_clone();
    let other = pushed(&mut work, "other");
    let topic = pushed(&mut work, "topic");
    work.git(&["switch", "topic"]);
    let (sink, session) = opened(&work).await;
    sink.opening_settled(&session).await;
    session.set_recording(Recording::WithBackground);

    for (branch, shown, reads) in [("other", other, 0), ("topic", topic, 1)] {
        let from = sink.events.lock().unwrap().len();
        let id = session
            .submit(RemoteWrite::DeleteRemoteBranch {
                target: row("origin", branch),
                expect: oid(&shown),
            })
            .map(|asked| asked.id)
            .expect("accepted");
        assert_eq!(write_settled(&sink, id).await, []);
        let ran = sink.commands_since(from);
        assert_eq!(
            times(&ran, "status"),
            reads,
            "the delete of origin/{branch}: {ran:#?}"
        );
    }
    session.close_and_wait().await;
}

/// The two ways a remote branch is HEAD's, each alone: HEAD's upstream
/// under another name, and the branch of HEAD's own name while HEAD is
/// measured against another.
#[tokio::test(flavor = "multi_thread")]
async fn a_remote_branch_delete_reads_the_status_for_heads_upstream_or_heads_name() {
    let (_bare, mut work) = origin_and_clone();
    let third = pushed(&mut work, "third");
    let other = pushed(&mut work, "other");
    let topic = pushed(&mut work, "topic");
    work.git(&["switch", "topic"]);
    work.git(&["branch", "--set-upstream-to", "origin/other"]);
    let (sink, session) = opened(&work).await;
    sink.opening_settled(&session).await;
    session.set_recording(Recording::WithBackground);

    for (branch, shown, reads) in [
        ("third", third, 0),
        ("topic", topic, 1),
        ("other", other, 1),
    ] {
        let from = sink.events.lock().unwrap().len();
        let id = session
            .submit(RemoteWrite::DeleteRemoteBranch {
                target: row("origin", branch),
                expect: oid(&shown),
            })
            .map(|asked| asked.id)
            .expect("accepted");
        assert_eq!(write_settled(&sink, id).await, []);
        let ran = sink.commands_since(from);
        assert_eq!(
            times(&ran, "status"),
            reads,
            "the delete of origin/{branch}: {ran:#?}"
        );
    }
    session.close_and_wait().await;
}

/// Whether HEAD is measured against the remote branch is decided as the
/// delete runs (`RepoSession::measures_head`): queued behind a switch to the
/// branch that tracks it, the delete reads the status the switch left. Asked
/// for while HEAD stood elsewhere, decided then it would read none, and the
/// screen would keep the upstream the delete took away.
#[tokio::test(flavor = "multi_thread")]
async fn a_remote_branch_delete_queued_behind_a_switch_reads_for_where_head_is_then() {
    let (_bare, mut work) = origin_and_clone();
    let topic = pushed(&mut work, "topic");
    let (sink, session) = opened(&work).await;
    sink.opening_settled(&session).await;
    session.set_recording(Recording::WithBackground);

    let switch = session
        .submit(TreeWrite::Checkout {
            target: platitude_core::branch::CheckoutTarget::Branch {
                name: "topic".into(),
            },
        })
        .map(|asked| asked.id)
        .expect("accepted");
    let delete = session
        .submit(RemoteWrite::DeleteRemoteBranch {
            target: row("origin", "topic"),
            expect: oid(&topic),
        })
        .map(|asked| asked.id)
        .expect("accepted");
    assert_eq!(write_settled(&sink, switch).await, []);
    assert_eq!(write_settled(&sink, delete).await, []);
    let started = sink
        .events
        .lock()
        .unwrap()
        .iter()
        .position(|e| matches!(e, SessionEvent::WriteStarted { id, .. } if *id == delete))
        .expect("the delete started");
    let ran = sink.commands_since(started);
    assert!(
        times(&ran, "status") >= 1,
        "HEAD tracks origin/topic as the delete runs: {ran:#?}"
    );
    assert!(
        last_status(&sink).upstream_counts.is_none(),
        "and the screen says topic tracks nothing"
    );
    session.close_and_wait().await;
}

/// The listing behind a remote branch delete carries the upstream it took
/// off: no `[gone]` warning for a delete asked for here
/// (`remote::delete_remote_branch`).
#[tokio::test(flavor = "multi_thread")]
async fn a_remote_branch_delete_leaves_no_gone_upstream_behind() {
    let (_bare, mut work) = origin_and_clone();
    let shown = pushed(&mut work, "topic");
    let (sink, session) = opened(&work).await;
    sink.opening_settled(&session).await;

    let id = session
        .submit(RemoteWrite::DeleteRemoteBranch {
            target: row("origin", "topic"),
            expect: oid(&shown),
        })
        .map(|asked| asked.id)
        .expect("accepted");
    assert_eq!(write_settled(&sink, id).await, []);

    let refs = sink
        .events
        .lock()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match e {
            SessionEvent::RefsLoaded { snapshot, .. } => Some(Arc::clone(snapshot)),
            _ => None,
        })
        .expect("the delete read the refs");
    let topic = refs
        .locals
        .iter()
        .find(|b| b.short == "topic")
        .expect("the branch here stays");
    assert_eq!(
        (topic.upstream.as_str(), topic.upstream_gone.as_str()),
        ("", "")
    );
    session.close_and_wait().await;
}

/// A branch of its own on `origin`, tracked here; the commit it went up
/// on.
fn pushed(work: &mut TestRepo, name: &str) -> String {
    work.git(&["switch", "-c", name, "main"]);
    work.commit_file(&format!("{name}.txt"), "ours\n", name);
    work.git(&["push", "-u", "origin", name]);
    work.git(&["switch", "main"]);
    work.git(&["rev-parse", &format!("origin/{name}")])
}
