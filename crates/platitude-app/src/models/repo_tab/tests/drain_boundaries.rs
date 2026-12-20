//! How a write's boundaries out of the feed — its start, its answer, its
//! settle — reach the run's watch (`write_watch`) and the tab's settling
//! (`hub::ask`, `settle_heard`, `settle_drained`), which of them the
//! toolbar's fetch and push rings turn between (`unshown`), and which
//! settled ids the tab keeps for the log's receipts.
//!
//! No test here has the QObject the tab posts itself through, so the call
//! it posts on hearing a settle (`settle_heard`) is made by hand, where Qt
//! would deliver it: behind every drain posted by then.

use super::super::*;
use super::drain_inputs::{OURS, SOMEBODY_ELSE, answered, standing_on, started};
use platitude_core::OperationKind as K;

/// The settle as the session says it. It carries only the id; `_kind`
/// keeps the calls reading like `answered` and `started`.
fn settle_msg(id: u64, _kind: K) -> TabMsg {
    TabMsg::WriteSettled { id }
}

/// One of the tab's drains as Qt delivers it: whatever its feed holds by
/// then, not what it held when the drain was posted (`hub::Feed`).
fn drain(tab: &mut RepoTab, feed: &Feed<TabMsg>) {
    tab.hear(feed.drain());
}

/// A run armed its watch and had an ask taken under `id` — by hand, since
/// `ask_session` needs a session.
fn watching(id: u64) -> RepoTab {
    let mut tab = RepoTab::default();
    tab.watch_next_write("press".into());
    tab.write_watch.asked(Some(id));
    tab
}

/// The feed's own messages reach the watch — the wiring `write_watch`'s
/// own tests cannot see — and another write's boundaries on the same feed
/// do not open it: a fetch pressed elsewhere is counted as an answer
/// (`write_seq`), so waiting on the count is fooled by it.
#[test]
fn the_boundaries_reach_the_watch_and_nothing_else_opens_it() {
    let mut tab = watching(OURS);
    tab.hear(vec![
        started(SOMEBODY_ELSE, K::Fetch),
        answered(SOMEBODY_ELSE, K::Fetch, ""),
        settle_msg(SOMEBODY_ELSE, K::Fetch),
    ]);
    tab.settle_drained(SOMEBODY_ELSE);
    assert_eq!(tab.write_seq, 1, "the answer is counted as an answer");
    assert!(
        !tab.wrote_through(),
        "but it is not the one being waited on"
    );

    tab.hear(vec![answered(OURS, K::Commit, "")]);
    assert_eq!(
        tab.write_watch_stage(),
        "answered",
        "git has this one; the reads behind it are still out"
    );
    assert!(!tab.wrote_through());

    tab.hear(vec![settle_msg(OURS, K::Commit)]);
    assert_eq!(
        tab.write_watch_stage(),
        "answered",
        "the session has said they are published; the models have yet to drain them"
    );
    assert!(!tab.wrote_through());

    tab.settle_drained(OURS);
    assert_eq!(tab.write_watch_stage(), "settled");
    assert!(tab.wrote_through());
}

/// A run finds its own answer by the id its watch holds, wherever it stands
/// among the notify's answers — a fetch answering ahead of it in the same
/// drain is not it — and reads it on any later look, whatever answered
/// since, until it arms again.
#[test]
fn the_runs_answer_is_found_by_the_watchs_id() {
    let op = |tab: &RepoTab| {
        tab.watched_answer()
            .as_ref()
            .map(|answer| answer.op.clone())
    };
    let mut tab = watching(OURS);
    tab.hear(vec![answered(SOMEBODY_ELSE, K::Fetch, "")]);
    assert_eq!(op(&tab), None, "another write's answer is not the run's");
    tab.hear(vec![
        answered(SOMEBODY_ELSE, K::Fetch, ""),
        answered(OURS, K::Reset, ""),
    ]);
    assert_eq!(op(&tab).as_deref(), Some(K::Reset.label()));
    tab.hear(vec![answered(SOMEBODY_ELSE, K::Fetch, "")]);
    assert_eq!(
        op(&tab).as_deref(),
        Some(K::Reset.label()),
        "a later notify's answers do not take its place"
    );
    assert_eq!(tab.watch_next_write("again".to_string()), "");
    assert_eq!(op(&tab), None, "a new arm waits for a new answer");
    let mut tab = RepoTab::default();
    tab.hear(vec![answered(SOMEBODY_ELSE, K::Fetch, "")]);
    assert_eq!(op(&tab), None, "nothing watched");
}

/// A press of another model's (`hub::ask_pressed`) reaches the tab as its
/// word on the feed: an armed watch keeps it there, ahead of its answer in
/// the same batch; one nobody armed keeps nothing.
#[test]
fn an_armed_watch_keeps_a_press_another_model_made() {
    let pressed = || TabMsg::Pressed {
        id: OURS,
        asked: crate::ops::Asked::PlanRun,
    };
    let mut tab = RepoTab::default();
    tab.watch_next_write("plan".into());
    tab.hear(vec![answered(OURS, K::Rebase, ""), pressed()]);
    assert_eq!(tab.write_watch_stage(), "answered");
    assert_eq!(
        tab.watched_answer()
            .as_ref()
            .map(|answer| answer.op.as_str()),
        Some(K::Rebase.label())
    );

    let mut tab = RepoTab::default();
    tab.hear(vec![pressed()]);
    assert_eq!(tab.write_watch_stage(), "asleep");
}

/// The run's write carries the lower id and finishes last. Ids come off one
/// counter for every session and answer to equality alone (`OperationId`):
/// nothing ties their order to the order writes finish, so a `>=` boundary
/// would open here on somebody else's answer.
#[test]
fn a_write_numbered_after_this_one_and_finished_first_does_not_open_it() {
    let mut tab = watching(OURS);
    assert!(!tab.wrote_through(), "nothing has answered yet");

    // Somebody else's write, in front in the queue and higher in the
    // numbering, all the way through.
    tab.hear(vec![
        started(SOMEBODY_ELSE, K::Branch),
        answered(SOMEBODY_ELSE, K::Branch, ""),
        settle_msg(SOMEBODY_ELSE, K::Branch),
    ]);
    tab.settle_drained(SOMEBODY_ELSE);
    assert!(
        !tab.wrote_through(),
        "an id past this one's is not this one's"
    );
    assert_eq!(
        tab.watched_write_id(),
        OURS as i32,
        "the watch keeps its own"
    );

    tab.hear(vec![
        answered(OURS, K::Commit, ""),
        settle_msg(OURS, K::Commit),
    ]);
    tab.settle_drained(OURS);
    assert!(tab.wrote_through(), "and this write's own finish opens it");
}

/// The mirror: one direction catches `>=`, the other `<=`.
#[test]
fn nor_does_one_numbered_before_it() {
    let mut tab = watching(SOMEBODY_ELSE);
    tab.hear(vec![
        started(OURS, K::Commit),
        answered(OURS, K::Commit, ""),
        settle_msg(OURS, K::Commit),
    ]);
    tab.settle_drained(OURS);
    assert!(!tab.wrote_through());

    tab.hear(vec![
        answered(SOMEBODY_ELSE, K::Branch, ""),
        settle_msg(SOMEBODY_ELSE, K::Branch),
    ]);
    tab.settle_drained(SOMEBODY_ELSE);
    assert!(tab.wrote_through());
}

#[test]
fn a_run_with_no_write_of_its_own_never_passes() {
    let mut tab = RepoTab::default();
    tab.hear(vec![
        started(OURS, K::Commit),
        answered(OURS, K::Commit, ""),
        settle_msg(OURS, K::Commit),
    ]);
    tab.settle_drained(OURS);
    assert_eq!(tab.write_watch_stage(), "asleep");
    assert_eq!(tab.watched_write_id(), 0);
    assert!(!tab.wrote_through());
}

/// The tab reports stage and id and refuses nothing: whether arming over a
/// write still out is a breach only the run knows — often that write is
/// one nobody pressed for, like a menu's read on its way open
/// (`AutoActDriver.beginWrite`).
#[test]
fn the_tab_says_where_the_watch_stands_and_judges_nothing() {
    let mut tab = watching(OURS);
    assert_eq!(tab.write_watch_stage(), "held");
    assert_eq!(tab.watched_write_id(), OURS as i32);

    tab.watch_next_write("press".into());
    assert_eq!(tab.write_watch_stage(), "armed", "and it arms regardless");
    assert_eq!(tab.watched_write_id(), 0);

    tab.hear(vec![answered(SOMEBODY_ELSE, K::Fetch, "")]);
    assert_eq!(
        tab.write_watch_stage(),
        "armed",
        "a write nothing is armed for leaves it where it is"
    );
}

/// A write keeps the tab settling from its asking past git's answer, until
/// what it left has been read again and drained into the models — what a
/// menu raised under it waits on before it stands its rows again
/// (`writesOutRevision`). One queued behind it keeps the tab settling
/// across the gap before it starts. A settle for an id this tab never
/// asked for (an unasked fetch's) settles nothing.
#[test]
fn a_write_settles_after_its_answer_not_at_it() {
    let mut tab = RepoTab::default();
    assert!(!tab.settling(), "a settled tab");
    tab.put_out(1, None);
    tab.put_out(2, None);
    assert!(tab.settling(), "asked for, and another queued behind it");
    tab.hear(vec![started(1, K::Commit)]);
    tab.hear(vec![answered(1, K::Commit, "")]);
    assert_eq!(tab.busy_count, 0, "git has answered");
    assert!(tab.settling(), "and its reading is still out");
    tab.hear(vec![TabMsg::WriteSettled { id: 9 }]);
    tab.settle_drained(9);
    assert!(
        tab.settling(),
        "a settle nobody here asked for settles nothing"
    );
    tab.hear(vec![TabMsg::WriteSettled { id: 1 }]);
    tab.settle_drained(1);
    assert!(
        tab.settling(),
        "its own reads are in, and the one queued behind has not started"
    );
    tab.hear(vec![started(2, K::Stash)]);
    tab.hear(vec![
        answered(2, K::Stash, ""),
        TabMsg::WriteSettled { id: 2 },
    ]);
    assert!(
        tab.settling(),
        "counted once, at its asking, and the models still to drain"
    );
    tab.settle_drained(2);
    assert!(!tab.settling());
}

/// A tab watching its own write `OURS`, asked for and out, and its feed
/// holding all the session says of that write: its start, its answer, and
/// — behind the reads the session made and published to the other models'
/// feeds — its settle. Each push posted one of the tab's drains; the
/// answer's stands in Qt's queue ahead of the models' drains, the settle's
/// behind them.
fn settled_on_the_feed() -> (RepoTab, Arc<Feed<TabMsg>>) {
    let feed = Arc::new(Feed::default());
    let mut tab = RepoTab {
        feed: Some(feed.clone()),
        ..watching(OURS)
    };
    tab.put_out(OURS, None);
    feed.push(started(OURS, K::Commit));
    feed.push(answered(OURS, K::Commit, ""));
    feed.push(TabMsg::WriteSettled { id: OURS });
    (tab, feed)
}

/// Neither the run's watch nor `settling` lets go on the settle itself.
fn assert_still_out(tab: &RepoTab, when: &str) {
    assert!(tab.settling(), "settling fell {when}");
    assert_eq!(
        tab.write_watch_stage(),
        "answered",
        "the watch opened {when}"
    );
    assert!(!tab.wrote_through(), "the barrier opened {when}");
}

/// The tab's drain posted at the answer runs ahead of the models' drains
/// and takes the settle with it, pushed since. The write is not through on
/// that: the models have not drained what it left. It is through at the
/// call the tab posted itself, which Qt delivers behind them.
#[test]
fn a_settle_taken_by_a_drain_posted_ahead_of_the_models_opens_nothing() {
    let (mut tab, feed) = settled_on_the_feed();
    drain(&mut tab, &feed);
    assert_still_out(&tab, "at a drain posted ahead of the models'");
    assert_eq!(
        tab.settled_writes(),
        vec![OURS as i32],
        "heard, for the log"
    );

    // The models' drains run here, then the drain the settle's push posted.
    drain(&mut tab, &feed);
    tab.settle_drained(OURS);
    assert!(!tab.settling());
    assert!(tab.wrote_through());
}

/// The same with two of the tab's drains standing ahead of the models' —
/// the start's and the answer's. A message the first left on the tab's own
/// feed would be taken by the second, still ahead of them.
#[test]
fn nor_does_a_second_drain_posted_ahead_of_them() {
    let (mut tab, feed) = settled_on_the_feed();
    drain(&mut tab, &feed);
    drain(&mut tab, &feed);
    assert_still_out(&tab, "at the second drain posted ahead of the models'");

    drain(&mut tab, &feed);
    tab.settle_drained(OURS);
    assert!(!tab.settling());
    assert!(tab.wrote_through());
}

/// Each call answers for the write it was posted for, and no other: the
/// call for one write stands in Qt's queue ahead of the drains carrying
/// what a later write left.
#[test]
fn a_call_lets_go_of_its_own_write_alone() {
    let mut tab = watching(SOMEBODY_ELSE);
    tab.put_out(OURS, None);
    tab.put_out(SOMEBODY_ELSE, None);
    tab.hear(vec![
        answered(OURS, K::Stage, ""),
        settle_msg(OURS, K::Stage),
        answered(SOMEBODY_ELSE, K::Commit, ""),
        settle_msg(SOMEBODY_ELSE, K::Commit),
    ]);
    tab.settle_drained(OURS);
    assert!(tab.settling(), "the later write's reads are still to drain");
    assert!(!tab.wrote_through());
    tab.settle_drained(SOMEBODY_ELSE);
    assert!(!tab.settling());
    assert!(tab.wrote_through());
}

/// Every write the tab sees settle is kept by id, oldest first and
/// bounded, whoever asked for it — the ones the command log's receipts are
/// asked after.
#[test]
fn the_writes_seen_settle_are_kept_for_the_logs_receipts() {
    let mut tab = RepoTab::default();
    assert!(tab.settled_writes().is_empty());
    tab.hear(vec![
        TabMsg::WriteSettled { id: 4 },
        TabMsg::WriteSettled { id: 2 },
    ]);
    assert_eq!(tab.settled_writes(), vec![4, 2]);
    tab.hear((10..20).map(|id| TabMsg::WriteSettled { id }).collect());
    assert_eq!(tab.settled_writes(), (12..20).collect::<Vec<i32>>());
}

/// A write that did not go on through `hub::ask` is counted from its start;
/// one asked for before the models have drained the last keeps the tab
/// settling.
#[test]
fn a_write_asked_elsewhere_settles_from_its_start() {
    let mut tab = RepoTab::default();
    tab.hear(vec![started(3, K::Fetch)]);
    assert!(tab.settling());
    tab.hear(vec![
        answered(3, K::Restore, ""),
        TabMsg::WriteSettled { id: 3 },
    ]);
    tab.put_out(4, None);
    tab.settle_drained(3);
    assert!(tab.settling());
}

/// A fetch nobody pressed as the bridge carries it (`BridgeSink`): off the
/// write state's surface, under the write's own id.
fn unasked(id: u64, kind: K, running: bool) -> TabMsg {
    TabMsg::AutoFetch {
        id,
        kind,
        running,
        error: String::new(),
    }
}

/// The toolbar's two rings: fetch's, push's.
fn rings(tab: &RepoTab) -> (bool, bool) {
    (tab.fetching, tab.pushing)
}

/// A pressed fetch turns the fetch ring, and a push the push ring, from
/// its start — not its asking — past git's answer and the session's
/// settle, until what it left is in the models.
#[test]
fn a_ring_turns_past_gits_answer_until_what_the_write_left_is_in_the_models() {
    for (kind, turning) in [(K::Fetch, (true, false)), (K::Push, (false, true))] {
        let mut tab = RepoTab::default();
        tab.put_out(OURS, None);
        assert_eq!(rings(&tab), (false, false), "{kind:?} asked for");
        tab.hear(vec![started(OURS, kind)]);
        assert_eq!(rings(&tab), turning, "{kind:?} started");
        tab.hear(vec![answered(OURS, kind, "")]);
        assert_eq!(tab.busy_count, 0, "git has answered the {kind:?}");
        assert_eq!(rings(&tab), turning, "and what it left is not read yet");
        tab.hear(vec![settle_msg(OURS, kind)]);
        assert_eq!(rings(&tab), turning, "read, and the models yet to drain it");
        tab.settle_drained(OURS);
        assert_eq!(rings(&tab), (false, false), "the {kind:?}'s ring stopped");
    }
}

/// The push ring turns for the pushes the toolbar's push waits for
/// (`RepoTab::push_turns`): a branch's push meets the push that lands where
/// it lands (`PushSpec::lands`) and no other, recording its upstream or
/// not; a `push --delete` meets only the push to the branch it deletes; a
/// tag's push meets none. Each footprint is the one core gives the write
/// as it takes it (an installed hub's session, which runs nothing).
#[test]
fn the_push_ring_turns_only_for_a_push_the_push_waits_for() {
    use platitude_core::remote::{PushForce, PushSpec, RemoteBranch, RemoteTag, TrackedBranch};
    use platitude_core::session::{FarTagWrite, RemoteWrite, Write};
    let commit = platitude_core::Oid::from_hex(&[b'1'; 40]).expect("an oid");
    let tab_id = crate::hub::testkit::installed_tab();
    crate::hub::testkit::open_installed_tab(tab_id);
    let footprint = |write: Write| {
        crate::hub::ask(tab_id, crate::hub::Gate::Open, write)
            .expect("taken")
            .footprint
    };
    let far = |branch: &str| RemoteBranch {
        remote: "origin".into(),
        branch: branch.into(),
    };
    let push = |local: &str, set_upstream: bool| {
        let target = far(local);
        Write::Remote(RemoteWrite::Push {
            spec: PushSpec {
                local: format!("refs/heads/{local}"),
                lands: target.tracking_ref(),
                target,
                set_upstream,
                force: PushForce::None,
            },
        })
    };
    let owners = crate::models::nav::testkit::owners(&["origin"]);
    let delete = footprint(Write::Remote(RemoteWrite::DeleteRemoteBranch {
        target: TrackedBranch::listed("origin/feature", &owners).expect("a remote branch"),
        expect: commit,
    }));
    let tag = footprint(Write::FarTag(FarTagWrite::Push {
        target: RemoteTag {
            remote: "origin".into(),
            tag: "v1".into(),
        },
        expect: None,
    }));
    let main_push = footprint(push("main", false));
    let feature_push = footprint(push("feature", false));
    let first_push = footprint(push("topic", true));
    for (footprint, main, feature) in [
        (delete, false, true),
        (tag, false, false),
        (main_push, true, false),
        (feature_push, false, true),
        (first_push, false, false),
    ] {
        let mut tab = RepoTab::default();
        tab.put_out(OURS, Some(footprint.clone()));
        tab.hear(vec![started(OURS, K::Push)]);
        assert!(tab.pushing, "{footprint:?} is a push-kind write out");
        assert_eq!(
            tab.push_turns("origin/main", standing_on("main").head()),
            main,
            "{footprint:?}: the push to origin/main"
        );
        assert_eq!(
            tab.push_turns("origin/feature", standing_on("feature").head()),
            feature,
            "{footprint:?}: the push to origin/feature"
        );
        tab.settle_drained(OURS);
        assert!(
            !tab.push_turns("origin/feature", standing_on("feature").head()),
            "{footprint:?} on screen"
        );
    }
}

/// A refused write's ring stops where a landed one's does: the settle
/// comes for both, and the answer stops neither.
#[test]
fn a_refused_push_turns_the_ring_as_long() {
    let mut tab = RepoTab::default();
    tab.hear(vec![
        started(OURS, K::Push),
        answered(OURS, K::Push, "! [rejected] main -> main (fetch first)"),
    ]);
    assert!(tab.pushing);
    tab.hear(vec![settle_msg(OURS, K::Push)]);
    assert!(tab.pushing);
    tab.settle_drained(OURS);
    assert!(!tab.pushing);
}

/// The interval's fetch and an opening's turn the fetch ring between the
/// same two boundaries, and count in nothing else: the tab is neither busy
/// nor settling for them.
#[test]
fn a_fetch_nobody_pressed_turns_the_ring_the_same_and_nothing_else() {
    for kind in [K::AutoFetch, K::OpenFetch] {
        let mut tab = RepoTab::default();
        tab.hear(vec![unasked(SOMEBODY_ELSE, kind, true)]);
        assert_eq!(rings(&tab), (true, false), "{kind:?} started");
        assert_eq!(tab.busy_count, 0);
        assert!(!tab.settling());

        tab.hear(vec![unasked(SOMEBODY_ELSE, kind, false)]);
        assert_eq!(tab.auto_fetch_seq, 1, "git has answered the {kind:?}");
        assert!(tab.fetching, "and what it brought is not read yet");
        tab.hear(vec![settle_msg(SOMEBODY_ELSE, kind)]);
        assert!(tab.fetching, "read, and the models yet to drain it");

        tab.settle_drained(SOMEBODY_ELSE);
        assert_eq!(rings(&tab), (false, false));
        assert!(!tab.settling());
    }
}

/// A ring is its own operation's. A commit and a pull turn neither — a
/// pull answers as a write of its own (`RepoTab::fetch_settled`) — and a
/// fetch out beside a push keeps turning once the push's result is in.
#[test]
fn each_ring_follows_its_own_operation() {
    let mut tab = RepoTab::default();
    tab.hear(vec![started(1, K::Commit), started(2, K::Pull)]);
    assert_eq!(rings(&tab), (false, false));
    tab.hear(vec![
        answered(1, K::Commit, ""),
        settle_msg(1, K::Commit),
        answered(2, K::Pull, ""),
        settle_msg(2, K::Pull),
    ]);
    assert_eq!(rings(&tab), (false, false));
    tab.settle_drained(1);
    tab.settle_drained(2);

    tab.hear(vec![started(3, K::Push), unasked(4, K::AutoFetch, true)]);
    assert_eq!(rings(&tab), (true, true));
    tab.hear(vec![answered(3, K::Push, ""), settle_msg(3, K::Push)]);
    tab.settle_drained(3);
    assert_eq!(rings(&tab), (true, false), "the fetch is still out");
    tab.hear(vec![
        unasked(4, K::AutoFetch, false),
        settle_msg(4, K::AutoFetch),
    ]);
    tab.settle_drained(4);
    assert_eq!(rings(&tab), (false, false));
}

/// The settles of the worktree being left never come (`forget_the_worktree`).
#[test]
fn standing_elsewhere_stops_the_rings() {
    let mut tab = RepoTab::default();
    tab.hear(vec![started(1, K::Push), unasked(2, K::OpenFetch, true)]);
    assert_eq!(rings(&tab), (true, true));
    tab.forget_the_worktree();
    assert_eq!(rings(&tab), (false, false));
}

/// A rename's wait and what it carries over there, and the doors a plan's
/// run holds, go with the worktree left: their answers were that session's
/// and do not come here (`BridgeSink::retire_reads`).
#[test]
fn standing_elsewhere_lets_every_presss_wait_go() {
    let mut tab = RepoTab::default();
    tab.answers.asked(
        Some(OURS),
        crate::ops::Asked::Rename {
            at: crate::ops::NameBox::Sidebar,
            carry: crate::ops::Carry::Branch {
                remote: "origin/topic".into(),
                to: "renamed".into(),
            },
        },
    );
    tab.answers
        .asked(Some(SOMEBODY_ELSE), crate::ops::Asked::PlanRun);
    assert!(tab.answers.waits().plan_run);
    tab.forget_the_worktree();
    assert_eq!(tab.answers.waits(), crate::ops::Waits::default());
    tab.hear(vec![
        answered(OURS, K::Branch, ""),
        answered(SOMEBODY_ELSE, K::Rebase, ""),
    ]);
    assert!(
        tab.rename_answers().is_empty(),
        "no box and nothing over there"
    );
}

/// A press of another model's whose answer came ahead of its word on the
/// feed (`hub::ask_pressed` tells it after the session took the write): the
/// batch's presses are read first, so the answer is the press's and the
/// doors it held open again.
#[test]
fn a_press_told_behind_its_answer_is_still_answered() {
    let mut tab = RepoTab::default();
    tab.hear(vec![
        answered(OURS, K::Rebase, ""),
        TabMsg::Pressed {
            id: OURS,
            asked: crate::ops::Asked::PlanRun,
        },
    ]);
    assert!(!tab.answers.waits().plan_run, "answered, not waiting on");
    assert_eq!(
        tab.answers_as(|answer| {
            matches!(answer.asked(), Some(crate::ops::Asked::PlanRun)).then_some(answer.kind)
        }),
        [K::Rebase]
    );
}

/// A tab standing down settles for nothing: the writes out it asked are
/// another session's to settle now — and says so as it stands down, ahead of
/// the hub letting that session go.
#[test]
fn standing_elsewhere_settles_for_nothing() {
    let mut tab = RepoTab::default();
    tab.put_out(OURS, None);
    assert!(tab.read_holds());
    assert!(tab.settling());
    tab.forget_the_worktree();
    assert!(!tab.settling());
    assert!(tab.read_holds(), "said as it stands down");
}
