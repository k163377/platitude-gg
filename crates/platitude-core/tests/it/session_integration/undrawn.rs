//! The commits only a hidden branch reaches, read beside the walk
//! (`session::undrawn`): ahead of the rows drawn, a hidden branch answers
//! what is asked of the rows (`platitude_core::publish`) as a drawn one
//! does. Asked of git once for where the branches stand, and told though the
//! rows draw the same.

use std::sync::Arc;

use super::operations::taken_over_from_inside;
use crate::support::TestRepo;
use crate::support::remote::origin_and_clone;
use crate::support::screen::passes_ended;
use crate::support::session::{
    CaptureSink, TestSession, open_hiding, open_with_doors, poll_landed,
};
use crate::support::wait::bounded;
use crate::support::{oid, replay_rows};
use platitude_core::oid::Oid;
use platitude_core::process::CommandEnd;
use platitude_core::publish::{WalkedRow, holders, range_rewrites_published, reaches};
use platitude_core::session::{
    CommitNode, PassStep, Recording, RefreshOutcome, SessionEvent, Undrawn,
};

/// `main` one behind `origin/main`, `topic` — where HEAD is — and `old` each
/// with a commit of their own on main's, which no remote has.
struct Behind {
    _bare: TestRepo,
    work: TestRepo,
    main: String,
    ahead: String,
    topic: String,
    old: String,
}

fn behind() -> Behind {
    let (bare, mut work) = origin_and_clone();
    let main = work.commit_file_id("a.txt", "two\n", "pushed");
    let ahead = work.commit_file_id("a.txt", "three\n", "pushed, and fetched alone");
    work.git(&["push", "origin", "main"]);
    work.git(&["reset", "--hard", "HEAD~1"]);
    work.git(&["switch", "--create", "old"]);
    let old = work.commit_file_id("o.txt", "o\n", "old work");
    work.git(&["switch", "--create", "topic", "main"]);
    let topic = work.commit_file_id("t.txt", "t\n", "topic work");
    Behind {
        _bare: bare,
        work,
        main,
        ahead,
        topic,
        old,
    }
}

const HIDDEN: [&str; 2] = ["refs/remotes/origin/", "refs/heads/old"];

impl Behind {
    /// The session with `origin` and `old` hidden, its graph settled.
    async fn opened(&self) -> (Arc<CaptureSink>, TestSession) {
        let (sink, session, _) = open_hiding(&self.work, &HIDDEN);
        settled(&sink, &session).await;
        (sink, session)
    }
}

/// The opening over, on the root, main's commit and topic's.
async fn settled(sink: &CaptureSink, session: &TestSession) {
    sink.opened_graph(session, 3).await;
    passes_ended(session).await;
}

/// What was said of HEAD's commit from event `from` on: which it was, and
/// whether a remote has it.
fn heads_marks(sink: &CaptureSink, from: usize) -> Vec<(Option<Oid>, bool)> {
    let events = sink.events.lock().expect("the events");
    let said = events[from..].iter().filter_map(|event| match event {
        SessionEvent::HeadPublished { oid, published } => Some((*oid, *published)),
        _ => None,
    });
    said.collect()
}

/// What was told last, and how often.
fn told(sink: &CaptureSink) -> (Arc<Undrawn>, usize) {
    let events = sink.events.lock().expect("the events");
    let told: Vec<&Arc<Undrawn>> = events
        .iter()
        .filter_map(|event| match event {
            SessionEvent::UndrawnRead { undrawn } => Some(undrawn),
            _ => None,
        })
        .collect();
    let last = told.last().map(|last| Arc::clone(last));
    (last.expect("told"), told.len())
}

fn walked(commit: &CommitNode) -> WalkedRow<'_> {
    WalkedRow {
        oid: commit.oid,
        parents: &commit.parents,
        published: commit.published,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hidden_branch_answers_as_a_drawn_one_does() {
    let r = behind();
    let (sink, session) = r.opened().await;
    let (undrawn, _) = told(&sink);
    let drawn = replay_rows(&sink.events.lock().expect("the events"));
    let drawn = || drawn.values().filter_map(|row| row.commit()).map(walked);
    let asked = || undrawn.rows().chain(drawn());
    let (main, ahead, topic, old) = (oid(&r.main), oid(&r.ahead), oid(&r.topic), oid(&r.old));

    // A rebase of topic onto `origin/main` moves the one commit no remote
    // has. The rows drawn hold no base to leave the rest out by.
    assert!(!range_rewrites_published(asked(), topic, ahead));
    assert!(range_rewrites_published(drawn(), topic, ahead));
    // `origin` has main's commit by way of the one it is ahead by.
    let origin = [(ahead, 0)];
    assert_eq!(holders(asked(), main, &origin), 1);
    assert_eq!(holders(drawn(), main, &origin), 0);
    assert_eq!(holders(asked(), ahead, &origin), 1, "its own");
    assert_eq!(holders(asked(), topic, &origin), 0);
    // Not merged where HEAD is, which the window alone cannot say.
    assert_eq!(reaches(asked(), topic, old), Some(false));
    assert_eq!(reaches(drawn(), topic, old), None);

    let published = |oid| undrawn.row_of(&oid).map(|row| row.published);
    assert_eq!(published(ahead), Some(true));
    assert_eq!(published(old), Some(false));
    assert_eq!(published(main), None, "drawn");
    session.close_and_wait().await;
}

/// The read goes by where the refs stand: a walk for anything else asks no
/// git for it again. One hidden branch moved draws no row anew, and what it
/// reaches now is told all the same.
#[tokio::test(flavor = "multi_thread")]
async fn it_is_asked_of_git_once_for_where_the_branches_stand() {
    let mut r = behind();
    let (sink, session) = r.opened().await;
    sink.opening_settled(&session).await;
    session.set_recording(Recording::WithBackground);
    let asked = |from: usize| {
        let ran = sink.commands_since(from);
        let reads = ran
            .iter()
            .filter(|ran| ran.contains("rev-list --date-order"));
        reads.count()
    };
    let now = || sink.events.lock().expect("the events").len();

    let from = now();
    let walk = session.refresh_log_tracked();
    let again = bounded("a walk for nothing new", walk.outcome()).await;
    assert_eq!(again, RefreshOutcome::Unchanged);
    assert_eq!(asked(from), 0, "nothing moved");

    let (_, before) = told(&sink);
    let from = now();
    r.work
        .git(&["update-ref", "refs/remotes/origin/main", &r.main]);
    poll_landed(&session).await;
    passes_ended(&session).await;
    assert_eq!(asked(from), 1);
    let (undrawn, after) = told(&sink);
    assert_eq!(after, before + 1);
    assert!(undrawn.row_of(&oid(&r.ahead)).is_none());
    assert!(undrawn.row_of(&oid(&r.old)).is_some());

    // A drawn branch moved onto it, the hidden ones standing as they did.
    r.work.git(&["branch", "--force", "main", &r.old]);
    poll_landed(&session).await;
    passes_ended(&session).await;
    assert_eq!(told(&sink).0.rows().count(), 0, "old's commit is drawn");
    session.close_and_wait().await;
}

/// HEAD on a commit only a hidden remote branch tells as sent: said once the
/// read of them is in, and never the other way before it — a rewrite of it
/// would go unwarned.
#[tokio::test(flavor = "multi_thread")]
async fn heads_commit_is_not_said_to_be_unsent_before_the_read_is_in() {
    let mut r = behind();
    r.work.git(&["switch", "main"]);
    let (sink, session) = r.opened().await;
    sink.opening_settled(&session).await;
    let said = heads_marks(&sink, 0);
    assert!(!said.is_empty() && said.iter().all(|at| *at == (Some(oid(&r.main)), true)));
    session.close_and_wait().await;
}

/// Nor by the walk a restart paints first, which leaves the tags to the one
/// behind it: the marks come down to HEAD's commit through one only a tag
/// tells.
#[tokio::test(flavor = "multi_thread")]
async fn heads_commit_is_not_said_to_be_unsent_ahead_of_the_tags() {
    let (_bare, mut work) = origin_and_clone();
    work.commit_file("a.txt", "two\n", "pushed");
    work.commit_file("a.txt", "three\n", "pushed, and tagged");
    work.git(&["tag", "v1"]);
    work.commit_file("a.txt", "four\n", "pushed, and fetched alone");
    work.git(&["push", "origin", "main"]);
    work.git(&["reset", "--hard", "HEAD~2"]);
    let (sink, session, _) = open_hiding(&work, &["refs/remotes/origin/"]);
    settled(&sink, &session).await;
    let from = sink.events.lock().expect("the events").len();

    session.restart_log();
    passes_ended(&session).await;
    assert_eq!(heads_marks(&sink, from), [], "sent it was, and is");
    session.close_and_wait().await;
}

/// A pass marks by where the remotes stood as it began, and they can move
/// ahead of its read of the hidden branches: what it made of them then is not
/// what the next pass goes by. Here `origin/main` moves while a restart's
/// second walk stands at the door.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_was_marked_by_where_the_remotes_stood_before_is_read_again() {
    let mut r = behind();
    r.work.git(&["switch", "main"]);
    r.work
        .git(&["update-ref", "refs/remotes/origin/main", &r.main]);
    let (sink, session, doors) = open_with_doors(&r.work);
    for key in HIDDEN {
        session.toggle_hiding(key, []);
    }
    settled(&sink, &session).await;

    let (reached, at_the_door) = tokio::sync::oneshot::channel();
    let (release, held) = std::sync::mpsc::channel::<()>();
    // Behind two passes stopped in a row, the restart's is left to land
    // whatever asks for the next (`asks::TAKEOVER_STREAK`).
    taken_over_from_inside(&doors, &session, PassStep::Swapping, |doors, session| {
        taken_over_from_inside(doors, session, PassStep::Swapping, |doors, session| {
            doors.run_inside_next_pass(PassStep::Swapping, move || {
                reached.send(()).expect("the test is waiting for the walk");
                held.recv().expect("the test lets the walk go");
            });
            session.restart_log();
        });
        session.refresh_log();
    });
    session.refresh_log();
    bounded("the restart's second walk", at_the_door)
        .await
        .expect("the walk reached the door");

    let from = sink.events.lock().expect("the events").len();
    r.work
        .git(&["update-ref", "refs/remotes/origin/main", &r.ahead]);
    let poll = session.refresh_poll_tracked();
    sink.wait_for("the refs as they moved", |events| {
        let mut since = events[from..].iter();
        since
            .any(|event| matches!(event, SessionEvent::RefsLoaded { .. }))
            .then_some(())
    })
    .await;
    release.send(()).expect("the walk is waiting");
    let polled = bounded("the poll", poll.outcome()).await;
    assert!(polled.landed(), "{polled:?}");
    passes_ended(&session).await;

    let published = |undrawn: &Undrawn, oid| undrawn.row_of(&oid).map(|row| row.published);
    assert_eq!(published(&told(&sink).0, oid(&r.ahead)), Some(true));
    let last = heads_marks(&sink, 0).last().copied();
    assert_eq!(last, Some((Some(oid(&r.main)), true)), "main is behind it");
    session.close_and_wait().await;
}

/// With no refs read to say where the hidden branches stand — here a branch
/// whose commit is gone fails every one —, git is asked for them by the
/// rules' own names.
#[tokio::test(flavor = "multi_thread")]
async fn with_no_refs_read_the_rules_name_the_hidden_branches() {
    let r = behind();
    let lost = r.work.path.join(".git/refs/heads/lost");
    std::fs::write(lost, format!("{}\n", "1".repeat(40))).expect("the branch");
    let (sink, session, _) = open_hiding(&r.work, &HIDDEN);
    let undrawn = sink
        .wait_for("what the hidden branches reach", |events| {
            events.iter().find_map(|event| match event {
                SessionEvent::UndrawnRead { undrawn } => Some(Arc::clone(undrawn)),
                _ => None,
            })
        })
        .await;
    let mut rows: Vec<_> = undrawn.rows().map(|row| (row.oid, row.published)).collect();
    let mut want = [(oid(&r.ahead), true), (oid(&r.old), false)];
    rows.sort();
    want.sort();
    assert_eq!(rows, want);
    assert_eq!(
        sink.count(|event| matches!(event, SessionEvent::RefsLoaded { .. })),
        0
    );
    session.close_and_wait().await;
}

/// A commit git holds as written, of HEAD's files: `parent` need not be
/// there, and `date` need not be one.
fn as_written(repo: &mut TestRepo, parent: &str, date: &str) -> String {
    let tree = repo.git(&["rev-parse", "HEAD^{tree}"]);
    let who = "T <t@example.com>";
    let commit = format!(
        "tree {tree}\nparent {parent}\nauthor {who} {date}\n\
         committer {who} 1700000000 +0000\n\nas written\n"
    );
    repo.write_file(".git/as-written", &commit);
    let path = repo.path.join(".git/as-written");
    let path = path.to_string_lossy();
    repo.git(&["hash-object", "-t", "commit", "-w", "--literally", &path])
}

/// A walk whose answer cannot be read stops its own pass, which is none
/// taken over: it is said, whatever became of the hidden history beside it —
/// here one git cannot walk either.
#[tokio::test(flavor = "multi_thread")]
async fn a_walk_that_cannot_be_read_is_said_beside_a_hidden_history_that_cannot_be_either() {
    let mut repo = TestRepo::init();
    let base = repo.commit_file_id("f.txt", "0\n", "base");
    let nowhere = "1".repeat(40);
    let aside = as_written(&mut repo, &nowhere, "1700000000 +0000");
    repo.git(&["update-ref", "refs/heads/aside", &aside]);
    let (sink, session, _) = open_hiding(&repo, &["refs/heads/aside"]);
    sink.opened_graph(&session, 1).await;
    passes_ended(&session).await;

    let undated = as_written(&mut repo, &base, "nodate +0000");
    repo.git(&["update-ref", "refs/heads/main", &undated]);
    session.refresh_log();
    passes_ended(&session).await;
    let stale = sink.count(|event| matches!(event, SessionEvent::LogStale { stale: true }));
    assert_eq!(stale, 1, "the graph on screen is an older one");
    session.close_and_wait().await;
}

/// What git is asked about HEAD's commit, for a walk that could not tell, is
/// let go of as one that can does: git may have looked before the refs moved,
/// and would answer after. And asked again by the next that cannot, though
/// the refs are back where they stood as it was asked.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_walk_that_can_tell_lets_go_of_what_git_was_asked_before_it() {
    let mut repo = TestRepo::init();
    let head = repo.commit_file_id("f.txt", "0\n", "base");
    let nowhere = "1".repeat(40);
    let aside = as_written(&mut repo, &nowhere, "1700000000 +0000");
    let hide = ["update-ref", "refs/heads/x/aside", aside.as_str()];
    repo.git(&hide);
    let (sink, session, _) = open_hiding(&repo, &["refs/heads/x/"]);
    sink.opening_settled(&session).await;
    let said = |times: usize| {
        let sink = &sink;
        async move {
            sink.wait_for("what is said of HEAD's commit", |events| {
                let said = events.iter().filter_map(|event| match event {
                    SessionEvent::HeadPublished { published, .. } => Some(*published),
                    _ => None,
                });
                let said: Vec<bool> = said.collect();
                (said.len() >= times).then_some(said)
            })
            .await
        }
    };
    assert_eq!(said(1).await, [false]);
    session.set_recording(Recording::WithBackground);

    let look = |event: &SessionEvent| match event {
        SessionEvent::CommandStarted { id, display, .. } => {
            display.contains("--not --remotes").then_some(*id)
        }
        _ => None,
    };
    let release = sink.park_once("git's look", move |event| look(event).is_some());
    // The refs moved, the question is put again.
    repo.git(&["branch", "more"]);
    poll_landed(&session).await;
    let asked = sink
        .wait_for("git asked about HEAD's commit", |events| {
            events.iter().find_map(look)
        })
        .await;
    repo.git(&["update-ref", "-d", "refs/heads/x/aside"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", &head]);
    poll_landed(&session).await;
    assert_eq!(said(2).await, [false, true]);

    release.send(()).expect("git's look is held");
    let ended = sink
        .wait_for("the end of it", |events| {
            events.iter().find_map(|event| match event {
                SessionEvent::CommandFinished { id, end, .. } if *id == asked => Some(*end),
                _ => None,
            })
        })
        .await;
    assert_eq!(ended, CommandEnd::Cancelled);

    repo.git(&["update-ref", "-d", "refs/remotes/origin/main"]);
    repo.git(&hide);
    poll_landed(&session).await;
    assert_eq!(said(3).await, [false, true, false]);
    session.close_and_wait().await;
}
