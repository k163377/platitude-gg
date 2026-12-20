//! A delete takes the commits only its name held off the graph when it is
//! accepted, and a refused one puts them back when git answers
//! (`session::leaving`; デザイン規約 §消す操作は先に画面から消す).
//!
//! Where the order against git's answer is the claim, git is held inside
//! the delete (a hook waiting on a file), so what the graph did is seen
//! while the answer provably has not come.

use std::sync::Arc;

use platitude_core::session::{
    FollowUp, PassHooks, PassStep, RefreshOutcome, RelaidRow, RepoSession, RuleBook, SessionEvent,
};

use crate::support::oid;
use crate::support::remote::{origin_and_clone, row};
use crate::support::session::{
    CaptureSink, PassDoors, TestSession, open_with_doors, opened, scenario, write_answer,
    write_settled,
};
use crate::support::wait::bounded;
use crate::support::{TestRepo, barrier_hook};
use platitude_core::session::{NameWrite, RemoteWrite, StashWrite, TreeWrite};

/// A branch off main with one commit nothing else holds; its id.
fn off_main(repo: &mut TestRepo, name: &str) -> String {
    repo.git(&["switch", "-c", name]);
    let tip = repo.commit_file_id(&format!("{name}.txt"), "u\n", &format!("{name} work"));
    repo.git(&["switch", "main"]);
    tip
}

/// The file a hook's barrier waits for, where no status reads it.
fn release_of(repo: &TestRepo) -> std::path::PathBuf {
    repo.path.join(".git").join("hook-release")
}

/// The rows of the `nth` graph laid out again (`LogRelaid`) among the events
/// from `from` on, by id — counted from a mark ([`mark`]) taken as the write
/// goes out: the opening lays the graph out again too, wherever another
/// worktree's reading lands after the walk.
async fn relaid(sink: &CaptureSink, from: usize, nth: usize) -> Vec<String> {
    sink.wait_for("the graph laid out again", |evs| {
        evs[from..]
            .iter()
            .filter_map(|e| match e {
                SessionEvent::LogRelaid { rows, .. } => Some(rows),
                _ => None,
            })
            .nth(nth)
            .map(|rows| {
                rows.iter()
                    .map(|row| match row {
                        RelaidRow::Moved { oid, .. } => oid.to_hex(),
                        RelaidRow::Made(row) => {
                            row.oid().map(|oid| oid.to_hex()).unwrap_or_default()
                        }
                    })
                    .collect()
            })
    })
    .await
}

/// Where the record stands now, for [`relaid`] to count from.
fn mark(sink: &CaptureSink) -> usize {
    sink.count(|_| true)
}

fn answered(sink: &CaptureSink, id: platitude_core::OperationId) -> bool {
    sink.count(|e| matches!(e, SessionEvent::WriteFinished { id: got, .. } if *got == id)) > 0
}

fn replaced(sink: &CaptureSink) -> usize {
    sink.count(|e| matches!(e, SessionEvent::LogReplaced { .. }))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_forced_delete_takes_what_only_it_held_off_the_graph_before_git_answers() {
    let (mut repo, _head) = scenario();
    let tip = off_main(&mut repo, "unmerged");
    let release = release_of(&repo);
    repo.write_hook("reference-transaction", &barrier_hook(&release));
    let (sink, session) = opened(&repo).await;
    sink.opened_graph(&session, 6).await;
    let swaps = replaced(&sink);

    let from = mark(&sink);
    let id = session
        .submit(NameWrite::DeleteBranch {
            at: crate::support::seen::at(&session, "refs/heads/unmerged"),
            name: "unmerged".into(),
            force: true,
        })
        .map(|asked| asked.id)
        .expect("accepted");
    let rows = relaid(&sink, from, 0).await;
    assert!(!answered(&sink, id), "git was still held inside the delete");
    assert_eq!(rows.len(), 5, "{rows:#?}");
    assert!(
        !rows.contains(&tip),
        "the branch's own commit is still drawn"
    );

    std::fs::write(&release, b"go").expect("release the hook");
    assert_eq!(write_settled(&sink, id).await, []);
    assert_eq!(
        replaced(&sink),
        swaps,
        "the walk behind the delete found the picture the stand-in drew"
    );
    session.close_and_wait().await;
}

/// A plain delete is refused unless the tip is merged into what the graph
/// draws anyway: it takes no commit with it, and lays nothing out.
#[tokio::test(flavor = "multi_thread")]
async fn a_plain_delete_lays_nothing_out() {
    let (repo, _head) = scenario();
    let (sink, session) = opened(&repo).await;
    sink.opened_graph(&session, 5).await;

    let id = session
        .submit(NameWrite::DeleteBranch {
            at: crate::support::seen::at(&session, "refs/heads/side"),
            name: "side".into(),
            force: false,
        })
        .map(|asked| asked.id)
        .expect("accepted");
    assert_eq!(write_settled(&sink, id).await, []);
    assert_eq!(
        sink.count(|e| matches!(e, SessionEvent::LogRelaid { .. })),
        0
    );
    session.close_and_wait().await;
}

/// Refused, the commits are back at the answer — before the reads behind
/// it, so the refusal is about rows on screen.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_delete_puts_its_commits_back_at_the_answer() {
    let (mut repo, _head) = scenario();
    let tip = off_main(&mut repo, "unmerged");
    let release = release_of(&repo);
    // Held, then aborted: git refuses the delete with the ref in place.
    let refuse = format!(
        "{}if [ \"$1\" = prepared ]; then exit 1; fi\n",
        barrier_hook(&release)
    );
    repo.write_hook("reference-transaction", &refuse);
    let (sink, session) = opened(&repo).await;
    sink.opened_graph(&session, 6).await;

    let from = mark(&sink);
    let id = session
        .submit(NameWrite::DeleteBranch {
            at: crate::support::seen::at(&session, "refs/heads/unmerged"),
            name: "unmerged".into(),
            force: true,
        })
        .map(|asked| asked.id)
        .expect("accepted");
    assert!(!relaid(&sink, from, 0).await.contains(&tip));

    std::fs::write(&release, b"go").expect("release the hook");
    assert!(
        write_answer(&sink, id).await.is_some(),
        "the hook refused the delete"
    );
    let back = relaid(&sink, from, 1).await;
    assert_eq!(back.len(), 6, "{back:#?}");
    assert!(
        back.contains(&tip),
        "the refused delete's commit stayed away"
    );

    assert_eq!(write_settled(&sink, id).await, []);
    {
        let events = sink.events.lock().unwrap();
        let at = |pred: &dyn Fn(&SessionEvent) -> bool| {
            events
                .iter()
                .enumerate()
                .skip(from)
                .filter(|(_, e)| pred(e))
                .map(|(at, _)| at)
                .collect::<Vec<_>>()
        };
        let answer =
            at(&|e| matches!(e, SessionEvent::WriteFinished { id: got, .. } if *got == id));
        let put_back = at(&|e| matches!(e, SessionEvent::LogRelaid { .. }));
        let refs = at(&|e| matches!(e, SessionEvent::RefsLoaded { .. }));
        let refs_behind = refs.iter().find(|at| **at > answer[0]);
        assert!(
            answer[0] < put_back[1] && refs_behind.is_none_or(|refs| put_back[1] < *refs),
            "the commits came back at the answer, not with the reads behind it: \
             answer {answer:?}, laid {put_back:?}, refs {refs:?}"
        );
    }
    session.close_and_wait().await;
}

/// A walk landing while the delete is out lays the same graph: it cannot
/// bring the commits back.
#[tokio::test(flavor = "multi_thread")]
async fn a_walk_landing_while_the_delete_is_out_keeps_the_commits_off() {
    let (mut repo, _head) = scenario();
    let tip = off_main(&mut repo, "unmerged");
    let release = release_of(&repo);
    repo.write_hook("reference-transaction", &barrier_hook(&release));
    let (sink, session) = opened(&repo).await;
    sink.opened_graph(&session, 6).await;
    let swaps = replaced(&sink);

    let from = mark(&sink);
    let id = session
        .submit(NameWrite::DeleteBranch {
            at: crate::support::seen::at(&session, "refs/heads/unmerged"),
            name: "unmerged".into(),
            force: true,
        })
        .map(|asked| asked.id)
        .expect("accepted");
    assert!(!relaid(&sink, from, 0).await.contains(&tip));
    let outcome = crate::support::wait::bounded(
        "a rebuild while git is held",
        session.refresh_log_tracked().outcome(),
    )
    .await;
    assert!(!answered(&sink, id), "git was still held inside the delete");
    assert_eq!(
        (outcome, replaced(&sink)),
        (RefreshOutcome::Unchanged, swaps),
        "the walk, which still sees the branch, drew it back"
    );

    std::fs::write(&release, b"go").expect("release the hook");
    assert_eq!(write_settled(&sink, id).await, []);
    session.close_and_wait().await;
}

/// A remote branch's delete takes what only the remote-tracking ref held,
/// held on the far side until the test has looked.
#[tokio::test(flavor = "multi_thread")]
async fn a_remote_branch_delete_takes_what_only_the_remote_held() {
    let (bare, mut work) = origin_and_clone();
    let theirs = their_branch(&bare, &mut work, "theirs");
    let release = release_of(&bare);
    bare.write_hook("pre-receive", &barrier_hook(&release));
    let (sink, session) = opened(&work).await;
    sink.opening_settled(&session).await;
    crate::support::wait::bounded("the opening's graph", session.wait_for_graph_passes()).await;

    let from = mark(&sink);
    let id = session
        .submit(RemoteWrite::DeleteRemoteBranch {
            target: row("origin", "theirs"),
            expect: oid(&theirs),
        })
        .map(|asked| asked.id)
        .expect("accepted");
    let rows = relaid(&sink, from, 0).await;
    assert!(!answered(&sink, id), "the push was still held over there");
    assert!(!rows.contains(&theirs), "{rows:#?}");

    std::fs::write(&release, b"go").expect("release the hook");
    assert_eq!(write_settled(&sink, id).await, []);
    session.close_and_wait().await;
}

/// A remote removed takes what only its remote-tracking refs held, at the
/// press: git is held inside a commit queued ahead of the removal, so the
/// graph laid out again is seen while git provably has not reached it.
/// The refs are every one its refspecs write, as git deletes them — a pull
/// request's head fetched into `prs/12` among them.
#[tokio::test(flavor = "multi_thread")]
async fn a_removed_remote_takes_what_only_its_branches_held_at_the_press() {
    let (bare, mut work) = origin_and_clone();
    let theirs = their_branch(&bare, &mut work, "theirs");
    let pulled = their_branch(&bare, &mut work, "pulled");
    work.git(&[
        "config",
        "--add",
        "remote.origin.fetch",
        "+refs/pull/*/head:refs/remotes/prs/*",
    ]);
    work.git(&["update-ref", "refs/remotes/prs/12", &pulled]);
    work.git(&["update-ref", "-d", "refs/remotes/origin/pulled"]);
    let release = hold_a_commit(&mut work);
    let (sink, session) = opened(&work).await;
    sink.opening_settled(&session).await;
    crate::support::wait::bounded("the opening's graph", session.wait_for_graph_passes()).await;

    let commit = commit_held(&sink, &session).await;
    let from = mark(&sink);
    let id = session
        .submit(RemoteWrite::RemoveRemote {
            name: "origin".into(),
        })
        .map(|asked| asked.id)
        .expect("accepted");
    let rows = relaid(&sink, from, 0).await;
    let early = answered(&sink, id);

    let_the_commit_go(&sink, &release, commit).await;
    assert!(!early, "git had not reached the removal");
    assert!(!rows.contains(&theirs), "{rows:#?}");
    assert!(!rows.contains(&pulled), "{rows:#?}");
    assert_eq!(write_settled(&sink, id).await, []);
    session.close_and_wait().await;
}

/// A tag is a starting point of the walk too: deleting the one tag on a
/// commit nothing else holds takes that commit off.
#[tokio::test(flavor = "multi_thread")]
async fn a_tag_delete_takes_what_only_the_tag_held() {
    let (mut repo, _head) = scenario();
    let lone = off_main(&mut repo, "lone");
    repo.git(&["tag", "lone-tag", "lone"]);
    repo.git(&["branch", "-D", "lone"]);
    let release = release_of(&repo);
    repo.write_hook("reference-transaction", &barrier_hook(&release));
    let (sink, session) = opened(&repo).await;
    sink.opened_graph(&session, 6).await;

    let from = mark(&sink);
    let id = session
        .submit(NameWrite::DeleteTag {
            at: crate::support::seen::at(&session, "refs/tags/lone-tag"),
            name: "lone-tag".into(),
        })
        .map(|asked| asked.id)
        .expect("accepted");
    let rows = relaid(&sink, from, 0).await;
    assert!(!answered(&sink, id), "git was still held inside the delete");
    assert!(!rows.contains(&lone), "{rows:#?}");

    std::fs::write(&release, b"go").expect("release the hook");
    assert_eq!(write_settled(&sink, id).await, []);
    session.close_and_wait().await;
}

/// A delete that landed while the walk behind it fell over stands on: the
/// record still holds its commit, and the graph laid out for the next
/// delete must not draw it back. The first walk to land lets it go.
#[tokio::test(flavor = "multi_thread")]
async fn a_landed_delete_whose_walk_failed_stays_off_the_graph() {
    let (mut repo, _head) = scenario();
    let first = off_main(&mut repo, "first");
    let second = off_main(&mut repo, "second");
    let (sink, session, doors) = open_with_doors(&repo);
    sink.opened_graph(&session, 7).await;

    doors.fail_every_pass(PassStep::Swapping);
    let id = session
        .submit(NameWrite::DeleteBranch {
            at: crate::support::seen::at(&session, "refs/heads/first"),
            name: "first".into(),
            force: true,
        })
        .map(|asked| asked.id)
        .expect("accepted");
    assert_eq!(
        write_settled(&sink, id).await,
        [FollowUp::Graph],
        "the walk behind the delete fell over"
    );

    let from = mark(&sink);
    let id = session
        .submit(NameWrite::DeleteBranch {
            at: crate::support::seen::at(&session, "refs/heads/second"),
            name: "second".into(),
            force: true,
        })
        .map(|asked| asked.id)
        .expect("accepted");
    let rows = relaid(&sink, from, 0).await;
    assert!(
        !rows.contains(&first),
        "the first delete's commit came back: {rows:#?}"
    );
    assert!(!rows.contains(&second), "{rows:#?}");
    assert_eq!(write_settled(&sink, id).await, [FollowUp::Graph]);

    doors.stop_failing();
    let outcome =
        crate::support::wait::bounded("a walk that lands", session.refresh_log_tracked().outcome())
            .await;
    assert!(outcome.landed(), "{outcome:?}");
    session.close_and_wait().await;
}

/// A branch somebody else pushed, fetched here and held by nothing but its
/// remote-tracking ref; its commit.
fn their_branch(bare: &TestRepo, work: &mut TestRepo, name: &str) -> String {
    let mut other = TestRepo::init();
    other.git(&["remote", "add", "origin", &bare.file_url()]);
    other.git(&["fetch", "origin"]);
    other.git(&["switch", "-c", name, "origin/main"]);
    let tip = other.commit_file_id(&format!("{name}.txt"), &format!("{name}\n"), "their work");
    other.git(&["push", "origin", name]);
    work.git(&["fetch", "origin"]);
    tip
}

/// A commit git is held inside until it is let go, so what is asked behind
/// it waits in the queue: what a press did before git ran is seen while git
/// provably has not. The file is staged, so the graph carries an uncommitted
/// row on top.
fn hold_a_commit(repo: &mut TestRepo) -> std::path::PathBuf {
    repo.write_file("held.txt", "content\n");
    repo.git(&["add", "held.txt"]);
    let release = release_of(repo);
    repo.write_hook("pre-commit", &barrier_hook(&release));
    release
}

async fn commit_held(
    sink: &CaptureSink,
    session: &std::sync::Arc<platitude_core::session::RepoSession>,
) -> platitude_core::OperationId {
    let id = session
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(session),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "held".into(),
            options: platitude_core::commit::CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("accepted");
    sink.wait_for("the commit reached git", |evs| {
        evs.iter()
            .any(|e| matches!(e, SessionEvent::WriteStarted { id: got, .. } if *got == id))
            .then_some(())
    })
    .await;
    id
}

/// Lets the held commit go and waits for git to have answered it. Judged
/// only after this: a failing assertion with git still held takes the
/// repository away under the hook's release file, and the run waits out the
/// hook's cap.
async fn let_the_commit_go(
    sink: &CaptureSink,
    release: &std::path::Path,
    commit: platitude_core::OperationId,
) {
    std::fs::write(release, b"go").expect("release the hook");
    assert_eq!(write_answer(sink, commit).await, None, "the held commit");
}

/// A worktree's path as git lists it — what the menu hands a removal. The
/// suite's temporary folder can come spelled otherwise (an 8.3 name on
/// Windows), and a removal is known by the listing's spelling.
fn listed_as(repo: &mut TestRepo, worktree: &std::path::Path) -> String {
    repo.git_in(worktree, &["rev-parse", "--show-toplevel"])
}

/// A stash entry is a row of its own: dropped, it leaves with the press.
#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_stash_leaves_the_graph_at_the_press() {
    let (mut repo, _head) = scenario();
    let stash = repo.git(&["rev-parse", "stash@{0}"]);
    let release = hold_a_commit(&mut repo);
    let (sink, session) = opened(&repo).await;
    let drawn = sink.opened_graph(&session, 6).await;

    let commit = commit_held(&sink, &session).await;
    let from = mark(&sink);
    let id = session
        .submit(StashWrite::Drop {
            oid: oid(&repo.git(&["rev-parse", "stash@{0}"])),
        })
        .map(|asked| asked.id)
        .expect("accepted");
    let rows = relaid(&sink, from, 0).await;
    let early = answered(&sink, id);

    let_the_commit_go(&sink, &release, commit).await;
    assert!(!early, "git had not reached the drop");
    assert!(!rows.contains(&stash), "{rows:#?}");
    assert_eq!(rows.len() as u32, drawn.total - 1, "{rows:#?}");
    assert_eq!(write_settled(&sink, id).await, []);
    session.close_and_wait().await;
}

/// A worktree on no branch is a starting point of the walk: removed, the
/// commits only it held leave with the press.
#[tokio::test(flavor = "multi_thread")]
async fn a_removed_worktree_takes_what_only_it_held_off_the_graph_at_the_press() {
    let (mut repo, _head) = scenario();
    let loose = repo.path.with_file_name("loose");
    let loose_arg = loose.to_string_lossy().into_owned();
    repo.git(&["worktree", "add", "--detach", &loose_arg]);
    repo.git_in(
        &loose,
        &[
            "commit",
            "--allow-empty",
            "-m",
            "only the worktree has this",
        ],
    );
    let tip = repo.git_in(&loose, &["rev-parse", "HEAD"]);
    let listed = listed_as(&mut repo, &loose);
    let release = hold_a_commit(&mut repo);
    let (sink, session) = opened(&repo).await;
    let drawn = sink.opened_graph(&session, 7).await;

    let commit = commit_held(&sink, &session).await;
    let from = mark(&sink);
    let id = session
        .submit(TreeWrite::RemoveWorktree {
            path: listed,
            name: "loose".into(),
        })
        .map(|asked| asked.id)
        .expect("accepted");
    let rows = relaid(&sink, from, 0).await;
    let early = answered(&sink, id);

    let_the_commit_go(&sink, &release, commit).await;
    assert!(!early, "git had not reached the removal");
    assert!(!rows.contains(&tip), "{rows:#?}");
    assert_eq!(rows.len() as u32, drawn.total - 1, "{rows:#?}");
    assert_eq!(write_settled(&sink, id).await, []);
    assert!(!loose.exists(), "git removed the folder");
    session.close_and_wait().await;
}

/// A worktree on no branch at `<repo>/../<folder>` with a commit nobody
/// else holds: its listed path and that commit.
fn loose_worktree(repo: &mut TestRepo, folder: &str) -> (String, String) {
    let at = repo.path.with_file_name(folder);
    let arg = at.to_string_lossy().into_owned();
    repo.git(&["worktree", "add", "--detach", &arg]);
    repo.git_in(
        &at,
        &[
            "commit",
            "--allow-empty",
            "-m",
            "only the worktree has this",
        ],
    );
    let tip = repo.git_in(&at, &["rev-parse", "HEAD"]);
    (listed_as(repo, &at), tip)
}

/// The reads behind a removal find nothing moved — its holds went at the
/// press — so the walk it asks for is what takes its commits out of the
/// record: without it, the next delete's laying-out draws them back.
#[tokio::test(flavor = "multi_thread")]
async fn a_landed_removal_s_commits_stay_off_the_next_delete_s_graph() {
    let (mut repo, _head) = scenario();
    let (listed, tip) = loose_worktree(&mut repo, "loose");
    let unmerged = off_main(&mut repo, "unmerged");
    let (sink, session) = opened(&repo).await;
    sink.opened_graph(&session, 7).await;

    let id = session
        .submit(TreeWrite::RemoveWorktree {
            path: listed,
            name: "loose".into(),
        })
        .map(|asked| asked.id)
        .expect("accepted");
    assert_eq!(write_settled(&sink, id).await, []);
    let from = mark(&sink);
    let id = session
        .submit(NameWrite::DeleteBranch {
            at: crate::support::seen::at(&session, "refs/heads/unmerged"),
            name: "unmerged".into(),
            force: true,
        })
        .map(|asked| asked.id)
        .expect("accepted");
    let rows = relaid(&sink, from, 0).await;
    assert!(!rows.contains(&unmerged), "{rows:#?}");
    assert!(
        !rows.contains(&tip),
        "the removed worktree's commit was drawn back: {rows:#?}"
    );
    assert_eq!(write_settled(&sink, id).await, []);
    session.close_and_wait().await;
}

/// Refused, a branchless worktree's commits are drawn again: laid out at the
/// answer where the record still holds them, else walked behind it — here a
/// commit lands ahead of the removal, and its walk, the holds already let
/// go, leaves them out of the record.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_removal_puts_its_commits_back_at_the_answer() {
    let (mut repo, _head) = scenario();
    let (listed, tip) = loose_worktree(&mut repo, "loose");
    // Work git will not throw away unforced.
    std::fs::write(
        repo.path.with_file_name("loose").join("untracked.txt"),
        b"work\n",
    )
    .expect("write into the worktree");
    let release = hold_a_commit(&mut repo);
    let (sink, session) = opened(&repo).await;
    // Its untracked work is a row of its own too, as this tree's staged file is.
    sink.opened_graph(&session, 8).await;

    let commit = commit_held(&sink, &session).await;
    let from = mark(&sink);
    let id = session
        .submit(TreeWrite::RemoveWorktree {
            path: listed,
            name: "loose".into(),
        })
        .map(|asked| asked.id)
        .expect("accepted");
    let gone = relaid(&sink, from, 0).await;

    let_the_commit_go(&sink, &release, commit).await;
    assert!(!gone.contains(&tip), "{gone:#?}");
    assert!(
        write_answer(&sink, id).await.is_some(),
        "git kept the worktree for its untracked work"
    );
    let answered_at = sink
        .events
        .lock()
        .unwrap()
        .iter()
        .position(|e| matches!(e, SessionEvent::WriteFinished { id: got, .. } if *got == id));
    let answered_at = answered_at.expect("the answer is in the record");
    sink.wait_for("the worktree's commit drawn again", |evs| {
        evs[answered_at..]
            .iter()
            .any(|e| drawn_in(e, &tip))
            .then_some(())
    })
    .await;
    assert_eq!(write_settled(&sink, id).await, []);
    session.close_and_wait().await;
}

/// Whether a graph event puts the commit `oid` (hex) on screen — laid out
/// again, swapped in, or streamed.
fn drawn_in(event: &SessionEvent, oid: &str) -> bool {
    match event {
        SessionEvent::LogRelaid { rows, .. } => rows.iter().any(|row| match row {
            RelaidRow::Moved { oid: at, .. } => at.to_hex() == oid,
            RelaidRow::Made(row) => row.oid().is_some_and(|at| at.to_hex() == oid),
        }),
        SessionEvent::LogReplaced { rows, .. } | SessionEvent::LogChunk { rows, .. } => rows
            .iter()
            .any(|row| row.oid().is_some_and(|at| at.to_hex() == oid)),
        _ => false,
    }
}

/// A worktree with a branch out holds no commit of its own, but marks the
/// branch as another's: the mark goes with the press, before git runs.
#[tokio::test(flavor = "multi_thread")]
async fn a_removed_worktree_s_branch_is_given_back_at_the_press() {
    let (mut repo, _head) = scenario();
    let out = repo.path.with_file_name("out");
    let out_arg = out.to_string_lossy().into_owned();
    repo.git(&["worktree", "add", "-b", "topic", &out_arg]);
    let listed = listed_as(&mut repo, &out);
    let release = hold_a_commit(&mut repo);
    let (sink, session) = opened(&repo).await;
    let held = |snapshot: &platitude_core::session::RefsSnapshot| {
        snapshot
            .locals
            .iter()
            .find(|branch| branch.short == "topic")
            .map(|branch| branch.held_elsewhere)
    };
    sink.wait_for("the branch read as the worktree's", |evs| {
        evs.iter()
            .rev()
            .find_map(|e| match e {
                SessionEvent::RefsLoaded { snapshot, .. } => held(snapshot),
                _ => None,
            })
            .filter(|held| *held)
    })
    .await;

    let commit = commit_held(&sink, &session).await;
    let from = sink.count(|_| true);
    let id = session
        .submit(TreeWrite::RemoveWorktree {
            path: listed,
            name: "out".into(),
        })
        .map(|asked| asked.id)
        .expect("accepted");
    sink.wait_for("the branch given back", |evs| {
        evs[from..]
            .iter()
            .find_map(|e| match e {
                SessionEvent::RefsLoaded { snapshot, .. } => held(snapshot),
                _ => None,
            })
            .filter(|held| !*held)
    })
    .await;
    let early = answered(&sink, id);

    let_the_commit_go(&sink, &release, commit).await;
    assert!(!early, "git had not reached the removal");
    assert_eq!(write_settled(&sink, id).await, []);
    session.close_and_wait().await;
}

/// A delete git is held inside — a branch off main, whose one commit nothing
/// else holds, off the graph already — and a worktree beside for the tab to
/// stand in next.
struct Deleting {
    repo: TestRepo,
    beside: std::path::PathBuf,
    /// The branch's commit.
    tip: String,
    release: std::path::PathBuf,
    sink: Arc<CaptureSink>,
    session: TestSession,
    doors: Arc<PassDoors>,
    id: platitude_core::OperationId,
}

/// [`Deleting`], git ending the delete as `ends` says once let go.
async fn deleting(ends: &str) -> Deleting {
    let (mut repo, _head) = scenario();
    let tip = off_main(&mut repo, "unmerged");
    let beside = repo.path.with_file_name("beside");
    repo.git(&["worktree", "add", "-b", "beside", &beside.to_string_lossy()]);
    let release = release_of(&repo);
    let held = format!("{}{ends}", barrier_hook(&release));
    repo.write_hook("reference-transaction", &held);
    let (sink, session, doors) = open_with_doors(&repo);
    sink.opened_graph(&session, 6).await;
    let from = mark(&sink);
    let id = session
        .submit(NameWrite::DeleteBranch {
            at: crate::support::seen::at(&session, "refs/heads/unmerged"),
            name: "unmerged".into(),
            force: true,
        })
        .map(|asked| asked.id)
        .expect("accepted");
    assert!(!relaid(&sink, from, 0).await.contains(&tip));
    Deleting {
        repo,
        beside,
        tip,
        release,
        sink,
        session,
        doors,
        id,
    }
}

impl Deleting {
    /// The session the tab stands on next, in the worktree beside, over the
    /// graph this one drew (`Hub::restand_tab`).
    fn stand_beside(&self, doors: Option<Arc<dyn PassHooks>>) -> (Arc<CaptureSink>, TestSession) {
        let drawn = self.session.take_drawn_graph(|| {});
        self.session.close();
        let sink = CaptureSink::over(&self.beside);
        let next = RepoSession::open_standing_in(
            crate::support::exec::isolated(),
            tokio::runtime::Handle::current(),
            self.beside.clone(),
            sink.clone(),
            doors,
            RuleBook::default(),
            Some(drawn),
        );
        (sink, TestSession::new(next))
    }

    /// Lets git go on, and answers what it said of the delete.
    async fn let_go(&self) -> Option<String> {
        std::fs::write(&self.release, b"go").expect("release the hook");
        write_answer(&self.sink, self.id).await
    }

    /// The branch made again where it stood, and `next` read since: whether
    /// its commit is drawn, as it is once no delete keeps it off.
    async fn drawn_once_made_again(&mut self, sink: &CaptureSink, next: &Arc<RepoSession>) -> bool {
        self.repo.git(&["branch", "unmerged", &self.tip]);
        let from = mark(sink);
        crate::support::session::poll_landed(next).await;
        sink.events.lock().unwrap()[from..]
            .iter()
            .any(|e| drawn_in(e, &self.tip))
    }
}

/// Waits out everything an opening reads and draws.
async fn opening_over(sink: &CaptureSink, session: &Arc<RepoSession>) {
    sink.opening_settled(session).await;
    bounded("the opening's worktrees", session.wait_for_carried_pass()).await;
    bounded("the opening's graph", session.wait_for_graph_passes()).await;
}

fn ever_drew(sink: &CaptureSink, oid: &str) -> bool {
    sink.count(|e| drawn_in(e, oid)) > 0
}

/// Waits for the word that `id` has been read for.
async fn read_for(sink: &CaptureSink, next: &Arc<RepoSession>, id: platitude_core::OperationId) {
    next.read_for(id.as_u64());
    sink.wait_for("the word for the delete", |evs| {
        evs.iter()
            .any(|e| matches!(e, SessionEvent::ReadFor { id: got } if *got == id))
            .then_some(())
    })
    .await;
}

/// The tab stood in another worktree while git is at the delete: the next
/// session's walks find the branch still, and its commit stays off the
/// graph — until the delete has landed and been read for, which puts it down.
#[tokio::test(flavor = "multi_thread")]
async fn a_delete_still_out_keeps_its_commits_off_in_the_worktree_the_tab_stands_in_next() {
    let mut deleting = deleting("").await;
    let (sink, next) = deleting.stand_beside(None);
    opening_over(&sink, &next).await;
    assert!(!answered(&deleting.sink, deleting.id), "git was still held");
    let listed = sink.count(|e| {
        matches!(e, SessionEvent::RefsLoaded { snapshot, .. }
            if snapshot.local_named("unmerged").is_some())
    });
    assert!(listed > 0, "the branch is there for a walk to find");
    assert!(!ever_drew(&sink, &deleting.tip), "drawn back by the walk");

    assert_eq!(deleting.let_go().await, None);
    read_for(&sink, &next, deleting.id).await;
    assert!(
        !ever_drew(&sink, &deleting.tip),
        "drawn back by the landing"
    );
    assert!(
        deleting.drawn_once_made_again(&sink, &next).await,
        "the delete was read for, and kept its commit off all the same"
    );
    next.close_and_wait().await;
    deleting.session.close_and_wait().await;
}

/// What ends git's delete as a hook turning it down.
const REFUSED: &str = "if [ \"$1\" = prepared ]; then exit 1; fi\n";

/// Refused after the tab moved on, the delete's commit is laid out again at
/// the word of it (`RepoSession::left_refused`), with nothing read.
#[tokio::test(flavor = "multi_thread")]
async fn a_delete_refused_after_the_tab_moved_on_puts_its_commits_back() {
    let deleting = deleting(REFUSED).await;
    let (sink, next) = deleting.stand_beside(None);
    opening_over(&sink, &next).await;
    assert!(!ever_drew(&sink, &deleting.tip), "drawn back by the walk");

    assert!(deleting.let_go().await.is_some(), "the hook refused it");
    let from = mark(&sink);
    next.left_refused(deleting.id.as_u64());
    assert!(relaid(&sink, from, 0).await.contains(&deleting.tip));
    next.close_and_wait().await;
    deleting.session.close_and_wait().await;
}

/// …and where no walk of the session standing there has landed yet, that
/// walk draws it: the graph handed on is not laid out again off readings not
/// made yet, which would take its uncommitted rows down.
#[tokio::test(flavor = "multi_thread")]
async fn a_delete_refused_ahead_of_the_first_walk_there_is_drawn_by_it() {
    let deleting = deleting(REFUSED).await;
    let (sink, next) = deleting.stand_beside(None);
    next.left_refused(deleting.id.as_u64());
    assert!(deleting.let_go().await.is_some(), "the hook refused it");
    opening_over(&sink, &next).await;
    let first = sink.events.lock().unwrap().iter().find_map(|e| match e {
        SessionEvent::LogRelaid { .. } => Some(("laid", drawn_in(e, &deleting.tip))),
        SessionEvent::LogReplaced { .. } => Some(("walked", drawn_in(e, &deleting.tip))),
        _ => None,
    });
    assert_eq!(first, Some(("walked", true)));
    next.close_and_wait().await;
    deleting.session.close_and_wait().await;
}

/// Landed with the walk behind it failed, the delete goes on keeping its
/// commits off as the tab moves on, and the first walk there — begun after it
/// landed, however many the last session had asked for — puts it down.
#[tokio::test(flavor = "multi_thread")]
async fn a_landed_delete_no_walk_answered_for_is_put_down_by_the_first_walk_there() {
    let mut deleting = deleting("").await;
    deleting.doors.fail_every_pass(PassStep::Swapping);
    for _ in 0..8 {
        let fell = deleting.session.refresh_log_tracked().outcome();
        assert_eq!(bounded("a failed walk", fell).await, RefreshOutcome::Failed);
    }
    assert_eq!(deleting.let_go().await, None);
    assert_eq!(
        write_settled(&deleting.sink, deleting.id).await,
        [FollowUp::Graph]
    );
    let (sink, next) = deleting.stand_beside(None);
    opening_over(&sink, &next).await;
    assert!(!ever_drew(&sink, &deleting.tip));
    assert!(
        deleting.drawn_once_made_again(&sink, &next).await,
        "the delete stands on past a walk begun after it landed"
    );
    next.close_and_wait().await;
    deleting.session.close_and_wait().await;
}

/// The read made for a delete walks whatever it finds moved: a walk that
/// failed behind the refs that lost the name left the record its commits,
/// and nothing else asks for another.
#[tokio::test(flavor = "multi_thread")]
async fn a_delete_read_for_is_walked_for_where_nothing_moved() {
    let deleting = deleting("").await;
    let doors = Arc::new(PassDoors::default());
    doors.fail_every_pass(PassStep::Swapping);
    let (sink, next) = deleting.stand_beside(Some(Arc::clone(&doors) as _));
    opening_over(&sink, &next).await;
    assert_eq!(deleting.let_go().await, None);
    let polled = next.refresh_poll_tracked().outcome();
    assert_eq!(
        bounded("the poll that finds the name gone", polled).await,
        RefreshOutcome::Failed
    );
    doors.stop_failing();
    read_for(&sink, &next, deleting.id).await;
    let stale = sink
        .events
        .lock()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match e {
            SessionEvent::LogStale { stale } => Some(*stale),
            _ => None,
        });
    assert_eq!(stale, Some(false), "walked ahead of the word");
    assert!(!ever_drew(&sink, &deleting.tip));
    next.close_and_wait().await;
    deleting.session.close_and_wait().await;
}
