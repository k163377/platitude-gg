//! The discard log's picked entry on the graph (`session::shown_discard`): the walk
//! takes its tips, the commits only those tips reach come out
//! provisional with every edge they send dashed, and taking the entry off
//! takes them away again. Where the rows stand as they are, the screen
//! follows with no walk (`session::shown`).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::support::TestRepo;
use crate::support::graph::replay_screen;
use crate::support::oid;
use crate::support::session::{CaptureSink, open_unawaited, open_with_doors, poll_landed};
use platitude_core::Oid;
use platitude_core::discards::{self, CopyOf, CopyOperation, Stands};
use platitude_core::graph::SegmentKind;
use platitude_core::session::{
    LogRow, PassStep, Recording, RepoSession, SessionEvent, ShownDiscard,
};

fn subjects(rows: &std::collections::BTreeMap<u32, LogRow>) -> Vec<String> {
    rows.values()
        .filter_map(LogRow::commit)
        .map(|commit| commit.subject.clone())
        .collect()
}

/// The commits drawn, the uncommitted row left out.
fn drawn(rows: &std::collections::BTreeMap<u32, LogRow>) -> Vec<Oid> {
    rows.values().filter_map(LogRow::oid).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_picked_entry_walks_what_only_its_tip_reaches_dashed() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "c1");
    let c2 = repo.commit_file_id("a.txt", "2\n", "c2");
    let c3 = repo.commit_file_id("a.txt", "3\n", "c3");
    repo.git(&["reset", "--hard", "HEAD~2"]);

    let (sink, session) = open_unawaited(&repo);
    sink.wait_for("the window without what the reset took", |evs| {
        let rows = crate::support::replay_rows(evs);
        (subjects(&rows) == ["c1"]).then_some(())
    })
    .await;

    let lost: HashSet<Oid> = [oid(&c3), oid(&c2)].into_iter().collect();
    session.show_discard(Some(ShownDiscard {
        tips: vec![oid(&c3)],
        lost,
        stashlike: HashSet::new(),
        stands: HashMap::new(),
    }));
    let rows = sink
        .wait_for("what the reset took, on the graph", |evs| {
            let rows = crate::support::replay_rows(evs);
            (subjects(&rows) == ["c3", "c2", "c1"]).then_some(rows)
        })
        .await;
    // The walk says it landed, for the entry it took: the screen then knows a
    // tip still undrawn is past the window.
    sink.wait_for("the entry walked for and answered", |evs| {
        evs.iter()
            .any(
                |e| matches!(e, SessionEvent::DiscardWalked { tip: Some(tip) } if *tip == oid(&c3)),
            )
            .then_some(())
    })
    .await;
    for row in rows.values() {
        let commit = row.commit().expect("a clean tree draws commits");
        let taken = commit.subject != "c1";
        assert_eq!(commit.provisional, taken, "{}", commit.subject);
        let sent: Vec<bool> = row
            .segments
            .iter()
            .filter(|s| s.kind == SegmentKind::OutOfNode)
            .map(|s| s.dashed)
            .collect();
        assert!(
            sent.iter().all(|dashed| *dashed == taken),
            "{}: {sent:?}",
            commit.subject
        );
    }

    // The same entry again — another pick with the same tips — is answered
    // too: the screen waits on that answer before its presses go live.
    let walked = |evs: &[SessionEvent]| {
        evs.iter()
            .filter(
                |e| matches!(e, SessionEvent::DiscardWalked { tip: Some(tip) } if *tip == oid(&c3)),
            )
            .count()
    };
    let before = walked(&sink.events.lock().expect("the events"));
    session.show_discard(Some(ShownDiscard {
        tips: vec![oid(&c3)],
        lost: [oid(&c3), oid(&c2)].into_iter().collect(),
        stashlike: HashSet::new(),
        stands: HashMap::new(),
    }));
    sink.wait_for("the same entry answered again", |evs| {
        (walked(evs) > before).then_some(())
    })
    .await;

    session.show_discard(None);
    let c1 = repo.git(&["rev-parse", "HEAD"]);
    screen_is(&sink, "the entry put down, its commits gone", &[&c1]).await;
    session.close_and_wait().await;
}

/// The commits on screen, top down, laid-again graphs included and the
/// uncommitted row left out.
fn on_screen(evs: &[SessionEvent]) -> Vec<String> {
    replay_screen(evs)
        .into_values()
        .filter(|row| !row.oid_hex.is_empty())
        .map(|row| row.oid_hex)
        .collect()
}

/// The commits on screen now.
fn screen_now(sink: &CaptureSink) -> Vec<String> {
    on_screen(&sink.events.lock().expect("the events"))
}

async fn screen_is(sink: &CaptureSink, what: &str, want: &[&str]) {
    sink.wait_for(what, |evs| (on_screen(evs) == want).then_some(()))
        .await;
}

/// The graphs laid again off the walk's record so far.
fn relays(sink: &CaptureSink) -> usize {
    sink.count(|e| matches!(e, SessionEvent::LogRelaid { .. }))
}

/// The walks git was asked for so far (`Recording::WithBackground`).
fn walks_asked(sink: &CaptureSink) -> usize {
    sink.count(walk_started)
}

fn walk_started(e: &SessionEvent) -> bool {
    matches!(e, SessionEvent::CommandStarted { display, .. } if display.contains(" log "))
}

/// The times the screen has said it stands with the entry whose first tip
/// is `tip` (`None`: with the entry put down).
fn told(sink: &CaptureSink, tip: Option<&str>) -> usize {
    let tip = tip.map(oid);
    sink.count(|e| matches!(e, SessionEvent::DiscardWalked { tip: told } if *told == tip))
}

/// Waits for the screen to say it stands with `tip`'s entry once more than
/// `before` times.
async fn told_again(sink: &CaptureSink, tip: Option<&str>, before: usize) {
    let tip_id = tip.map(oid);
    sink.wait_for("the entry's answer", |evs| {
        let now = evs
            .iter()
            .filter(|e| matches!(e, SessionEvent::DiscardWalked { tip: told } if *told == tip_id))
            .count();
        (now > before).then_some(())
    })
    .await;
}

/// Every graph pass and laying asked so far has ended.
async fn passes_ended(session: &Arc<RepoSession>) {
    crate::support::wait::bounded("the graph's passes", session.wait_for_graph_passes()).await;
}

/// An entry of `tips`, `lost` the commits only they reach.
fn entry(tips: &[&str], lost: &[&str]) -> ShownDiscard {
    ShownDiscard {
        tips: tips.iter().map(|tip| oid(tip)).collect(),
        lost: lost.iter().map(|one| oid(one)).collect(),
        stashlike: HashSet::new(),
        stands: HashMap::new(),
    }
}

/// `c1` on main, and `c3` on `c2` on it, which a reset took off main.
struct ResetAway {
    repo: TestRepo,
    c1: String,
    c2: String,
    c3: String,
}

fn reset_away() -> ResetAway {
    let mut repo = TestRepo::init();
    let c1 = repo.commit_file_id("a.txt", "1\n", "c1");
    let c2 = repo.commit_file_id("a.txt", "2\n", "c2");
    let c3 = repo.commit_file_id("a.txt", "3\n", "c3");
    repo.git(&["reset", "--hard", "HEAD~2"]);
    ResetAway { repo, c1, c2, c3 }
}

impl ResetAway {
    /// The session on it, the opening's graph drawn and every pass ended,
    /// each walk asked for told from then on.
    async fn opened(&self) -> (Arc<CaptureSink>, crate::support::session::TestSession) {
        let (sink, session) = open_unawaited(&self.repo);
        sink.opened_graph(&session, 1).await;
        session.set_recording(Recording::WithBackground);
        (sink, session)
    }

    /// What the reset took, on the graph: walked for, its tip having no row.
    async fn reset_shown(&self, sink: &CaptureSink, session: &Arc<RepoSession>) {
        let before = told(sink, Some(&self.c3));
        session.show_discard(Some(entry(&[&self.c3], &[&self.c3, &self.c2])));
        told_again(sink, Some(&self.c3), before).await;
        screen_is(sink, "what the reset took", &[&self.c3, &self.c2, &self.c1]).await;
        passes_ended(session).await;
    }
}

/// An entry put over rows the graph has, and one put down, are laid off the
/// walk's record at once: the rows only the entry before held go, and the
/// screen's answer is told without waiting on a walk — the walk behind the
/// rows taken off only fills the window from below.
#[tokio::test(flavor = "multi_thread")]
async fn an_entry_over_rows_drawn_or_put_down_is_laid_at_once() {
    let r = reset_away();
    let (sink, session) = r.opened().await;
    r.reset_shown(&sink, &session).await;

    // The older commit alone: the newer goes, laid off the record; the older
    // stays, its row already drawn for it.
    let (laid, before) = (relays(&sink), told(&sink, Some(&r.c2)));
    session.show_discard(Some(entry(&[&r.c2], &[&r.c2])));
    told_again(&sink, Some(&r.c2), before).await;
    assert_eq!(screen_now(&sink), [r.c2.as_str(), r.c1.as_str()]);
    assert!(relays(&sink) > laid, "the row went with a laying");
    passes_ended(&session).await;

    // Put down: what it brought goes the same way.
    let (laid, before) = (relays(&sink), told(&sink, None));
    session.show_discard(None);
    told_again(&sink, None, before).await;
    assert_eq!(screen_now(&sink), [r.c1.as_str()]);
    assert!(relays(&sink) > laid, "the row went with a laying");
    passes_ended(&session).await;
    assert_eq!(
        screen_now(&sink),
        [r.c1.as_str()],
        "the walk behind brought nothing back"
    );

    session.close_and_wait().await;
}

/// An entry whose tips the graph already draws — a tag deleted on a commit
/// main holds — is put on and taken off with no walk at all.
#[tokio::test(flavor = "multi_thread")]
async fn an_entry_on_rows_drawn_walks_nothing() {
    let r = reset_away();
    let (sink, session) = r.opened().await;
    let walked = walks_asked(&sink);

    let before = told(&sink, Some(&r.c1));
    session.show_discard(Some(entry(&[&r.c1], &[])));
    told_again(&sink, Some(&r.c1), before).await;
    passes_ended(&session).await;
    let before = told(&sink, None);
    session.show_discard(None);
    told_again(&sink, None, before).await;
    passes_ended(&session).await;

    assert_eq!(walks_asked(&sink), walked, "no walk was asked for");
    assert_eq!(screen_now(&sink), [r.c1.as_str()]);
    session.close_and_wait().await;
}

/// A walk reads the entry it starts from as it sets off: one out for an
/// entry put down since lands with its rows, which the screen then lays
/// off again (`RepoSession::draw_shown_if_moved`).
// `worker_threads = 2`: the hook below parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_walk_out_for_an_entry_put_down_since_is_drawn_over() {
    let r = reset_away();
    let (sink, session) = r.opened().await;
    // The walk the entry asks for, held once it has read its starts.
    let release = sink.park_once("the entry's walk", walk_started);
    session.show_discard(Some(entry(&[&r.c3], &[&r.c3, &r.c2])));
    sink.wait_for("the entry's walk parked", |evs| {
        evs.iter().any(walk_started).then_some(())
    })
    .await;
    // Put down while the walk is out: nothing of it is on screen yet.
    let before = told(&sink, None);
    session.show_discard(None);
    told_again(&sink, None, before).await;
    release.send(()).expect("let the walk go");
    passes_ended(&session).await;
    assert_eq!(
        screen_now(&sink),
        [r.c1.as_str()],
        "the rows the walk brought for the entry put down went"
    );

    session.close_and_wait().await;
}

/// An entry picked again while the walk for the one picked over it is out
/// stands where it did before only once its rows are back: putting it over
/// took them off.
// `worker_threads = 2`: the hook below parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_entry_picked_again_under_another_entrys_walk_waits_for_its_rows() {
    let mut r = reset_away();
    let elsewhere = r.repo.git(&[
        "commit-tree",
        "HEAD^{tree}",
        "-p",
        "HEAD",
        "-m",
        "elsewhere",
    ]);
    let (sink, session) = r.opened().await;
    r.reset_shown(&sink, &session).await;

    // Another entry, whose tip has no row: its walk, held once it has read
    // its starts.
    let walks = walks_asked(&sink);
    let release = sink.park_once("the other entry's walk", walk_started);
    session.show_discard(Some(entry(&[&elsewhere], &[&elsewhere])));
    // Counted past the first entry's walk, on record too: an entry picked
    // before this walk sets off is the one it walks for, and parked it
    // answers nothing.
    sink.wait_for("the other entry's walk parked", |evs| {
        (evs.iter().filter(|e| walk_started(e)).count() > walks).then_some(())
    })
    .await;
    screen_is(&sink, "the first entry's rows taken off", &[&r.c1]).await;

    let before = told(&sink, Some(&r.c3));
    session.show_discard(Some(entry(&[&r.c3], &[&r.c3, &r.c2])));
    told_again(&sink, Some(&r.c3), before).await;
    assert_eq!(
        screen_now(&sink),
        [r.c3.as_str(), r.c2.as_str(), r.c1.as_str()],
        "answered with its rows on screen"
    );
    release.send(()).expect("let the walk go");
    passes_ended(&session).await;
    assert_eq!(
        screen_now(&sink),
        [r.c3.as_str(), r.c2.as_str(), r.c1.as_str()]
    );

    session.close_and_wait().await;
}

/// An entry that would draw a row left otherwise than the one before drew
/// it — here a commit the entry before marked provisional that this one
/// does not — is walked for: a laying keeps how each row draws.
#[tokio::test(flavor = "multi_thread")]
async fn an_entry_drawing_a_row_otherwise_walks() {
    let r = reset_away();
    let (sink, session) = r.opened().await;
    r.reset_shown(&sink, &session).await;

    let before = told(&sink, Some(&r.c2));
    session.show_discard(Some(entry(&[&r.c2], &[])));
    told_again(&sink, Some(&r.c2), before).await;
    let rows = crate::support::replay_rows(&sink.events.lock().expect("the events"));
    let drawn: Vec<(Oid, bool)> = rows
        .values()
        .filter_map(LogRow::commit)
        .map(|commit| (commit.oid, commit.provisional))
        .collect();
    assert_eq!(drawn, [(oid(&r.c2), false), (oid(&r.c1), false)]);

    session.close_and_wait().await;
}

/// … and walked for once: where that fails, the polls after it leave it be.
#[tokio::test(flavor = "multi_thread")]
async fn an_entry_whose_walk_failed_is_not_walked_for_by_every_poll() {
    let r = reset_away();
    let (sink, session, doors) = open_with_doors(&r.repo);
    sink.opened_graph(&session, 1).await;
    r.reset_shown(&sink, &session).await;

    doors.fail_every_pass(PassStep::Swapping);
    session.show_discard(Some(entry(&[&r.c2], &[])));
    passes_ended(&session).await;
    let failed = || sink.count(|e| matches!(e, SessionEvent::OpFailed { op, .. } if *op == "log"));
    assert_eq!(failed(), 1);
    poll_landed(&session).await;
    passes_ended(&session).await;
    assert_eq!(failed(), 1);
    session.close_and_wait().await;
}

/// A hunk thrown out of `f.txt`, its other hunk left: the copy, whose base
/// is the file as the discard left it, a commit made for it on HEAD.
async fn hunk_copy(repo: &mut TestRepo) -> (String, String) {
    let lines = |kept: &[usize]| -> String {
        (1..=20)
            .map(|n| {
                if kept.contains(&n) {
                    format!("edit {n}\n")
                } else {
                    format!("line {n}\n")
                }
            })
            .collect()
    };
    repo.commit_file("f.txt", &lines(&[]), "c1");
    repo.write_file("f.txt", &lines(&[3, 17]));
    let (workdir, dir) = (repo.path.clone(), repo.path.join(".git"));
    let tracked = ["f.txt".to_string()];
    let of = CopyOf {
        workdir: &workdir,
        git_dir: &dir,
        tracked: &tracked,
        untracked: &[],
        operation: CopyOperation::Hunk,
        touches_index: false,
        moved: None,
    };
    let (executor, cancel) = crate::support::exec::env();
    let copied = discards::copy_work(&executor, &of, &cancel)
        .await
        .expect("copy")
        .expect("work to copy");
    repo.write_file("f.txt", &lines(&[17]));
    assert!(
        discards::record_copy(&executor, &workdir, &dir, &copied, true, &cancel)
            .await
            .expect("record")
    );
    let copy = repo.git(&["rev-parse", discards::RECORD_REF]);
    let head = repo.git(&["rev-parse", "HEAD"]);
    (copy, head)
}

/// A copy whose base is a commit made for it draws on the commit that base
/// was made on — as the uncommitted row it was — and the base draws no row.
#[tokio::test(flavor = "multi_thread")]
async fn a_copy_on_a_base_of_its_own_draws_on_head() {
    let mut repo = TestRepo::init();
    let (copy, head) = hunk_copy(&mut repo).await;
    let made = oid(&repo.git(&["rev-parse", &format!("{copy}^1")]));
    assert_ne!(made, oid(&head), "the base is a commit of its own");

    let (sink, session) = open_unawaited(&repo);
    sink.wait_for("the window", |evs| {
        let rows = crate::support::replay_rows(evs);
        (drawn(&rows) == [oid(&head)]).then_some(())
    })
    .await;
    session.show_discard(Some(ShownDiscard {
        tips: vec![oid(&copy)],
        lost: [oid(&copy)].into_iter().collect(),
        stashlike: [oid(&copy)].into_iter().collect(),
        stands: [(
            oid(&copy),
            Stands {
                made,
                on: oid(&head),
            },
        )]
        .into_iter()
        .collect(),
    }));
    let rows = sink
        .wait_for("the copy on HEAD, its base no row", |evs| {
            let rows = crate::support::replay_rows(evs);
            drawn(&rows).contains(&oid(&copy)).then_some(rows)
        })
        .await;
    assert_eq!(drawn(&rows), vec![oid(&copy), oid(&head)]);
    let row = rows
        .values()
        .filter_map(LogRow::commit)
        .find(|row| row.oid == oid(&copy))
        .expect("the copy's row");
    assert_eq!(row.parents.to_vec(), vec![oid(&head)]);
    session.close_and_wait().await;
}

/// A copy that went to the stashes keeps its base: the stash draws on the
/// commit the base was made on, and the base draws no row.
#[tokio::test(flavor = "multi_thread")]
async fn a_stash_on_a_base_of_its_own_draws_on_head() {
    let mut repo = TestRepo::init();
    let (copy, head) = hunk_copy(&mut repo).await;
    repo.git(&["stash", "store", "-m", "kept", &copy]);

    let (sink, session) = open_unawaited(&repo);
    let rows = sink
        .wait_for("the stash on HEAD, its base no row", |evs| {
            let rows = crate::support::replay_rows(evs);
            drawn(&rows).contains(&oid(&copy)).then_some(rows)
        })
        .await;
    assert_eq!(drawn(&rows), vec![oid(&copy), oid(&head)]);
    session.close_and_wait().await;
}
