//! The tab's own half of a stage pressed ahead of git: what the Commit button
//! waits on (`commit_waits`, `staging_unseen`) and the notify that has
//! the page draw the presses again (`staging_seq`). The presses are the hub's
//! (`ops::StageAhead`, tested in `ops::tests::stage_ahead`): a hub is installed
//! on the test's thread with one tab and no session, so nothing reaches git —
//! a write asked at the door is accepted by nobody, and a press is written
//! down as the door would.

use std::collections::HashSet;

use super::super::*;
use super::drain_inputs::{standing_on, started};
use crate::encode::Routing;
use crate::ops::{Reach, Reader, Side, Spot};
use platitude_core::OperationKind as K;
use platitude_core::footprint::{Footprint, Scope};
use platitude_core::status::{StatusItem, WorktreeStatus};

const STAGE: u64 = 7;
const NEXT: u64 = 8;
const FETCH: u64 = 9;

/// Status stamps either side of a write's end.
const FENCE: u64 = 41;
const AFTERWARDS: u64 = 42;

const READERS: [Reader; 4] = [
    Reader::Conflicts,
    Reader::Unstaged,
    Reader::Staged,
    Reader::Counts,
];

const LOCKED: &str = "fatal: Unable to create '.git/index.lock': File exists.";

/// A tab on the installed hub's one tab, sharing its writes out as a page
/// does (`attach_feed`).
fn tab() -> RepoTab {
    let tab_id = crate::hub::testkit::installed_tab();
    RepoTab {
        tab_id,
        outs: crate::hub::outs_of(tab_id).expect("the installed tab"),
        ..RepoTab::default()
    }
}

/// A stage press on `path` accepted under `id`: the door's half (`hub::ask`
/// puts the write on, `ask_session` reads the writes out again), then the
/// press's own (`pressed_ahead`).
fn press(tab: &mut RepoTab, id: u64, path: &str) {
    tab.outs
        .borrow_mut()
        .out(id, Some(Footprint::of([Scope::Tree])));
    tab.read_writes_out(false);
    let reach = Reach::Paths([path.to_string()].into_iter().collect::<HashSet<_>>());
    assert!(
        tab.pressed_ahead(Side::Stage, reach, Some(id)),
        "the press moves what QML reads"
    );
}

/// Every reader draws a status that looked at `looked`, and the tab drains
/// what the hub queued on its feed for that — nothing put there by hand.
fn every_reader_drew(tab: &mut RepoTab, looked: u64) {
    for reader in READERS {
        crate::hub::status_drawn(tab.tab_id, reader, looked);
    }
    let told = crate::hub::testkit::tab_feed_drained(tab.tab_id);
    tab.hear(told);
}

/// The tab stands in another worktree, in the product's order
/// (`RepoPage.leaveWorktree`, `TabsModel::stand_at`): the page forgets what
/// it waited on (`RepoTab::restand`) and the hub's stand begins
/// (`hub::tree_forgotten`), then the hub's own restand lets go of the old
/// session — opened here, on the runtime nobody drives — and with it its
/// presses (`Hub::restand_tab`).
fn stand_elsewhere(tab: &mut RepoTab) {
    use platitude_core::remote::HeadPush;
    let id = tab.tab_id;
    crate::hub::testkit::open_installed_tab(id);
    tab.forget_the_worktree();
    crate::hub::tree_forgotten(id, standing_on(""), HeadPush::default());
    crate::hub::Hub::with(|hub| hub.restand_tab(id, std::path::PathBuf::from("elsewhere")));
}

/// The stand of [`stand_elsewhere`] ends as it does in the product: the
/// session stood in opens (`TabMsg::Opened`), and its worktree draws where
/// HEAD is, which the hub tells the tab (`TabMsg::TreeDrawn`).
fn stand_ends(tab: &mut RepoTab) {
    use platitude_core::remote::HeadPush;
    tab.hear(vec![TabMsg::Opened {
        title: "repo".into(),
        path: "elsewhere".into(),
        refs_as_files: true,
    }]);
    crate::hub::tree_drawn(tab.tab_id, standing_on("side"), HeadPush::default());
    let told = crate::hub::testkit::tab_feed_drained(tab.tab_id);
    tab.hear(told);
    assert!(!tab.standing, "open and drawn");
}

/// A stage press landed, its fence at `reads_from`.
fn answer_at(id: u64, reads_from: u64) -> TabMsg {
    TabMsg::WriteState {
        own_words: String::new(),
        id,
        kind: K::Stage,
        running: false,
        error: String::new(),
        report: None,
        head_seq: 0,
        reads_from,
    }
}

fn answer(id: u64, kind: K, error: &str) -> TabMsg {
    TabMsg::WriteState {
        own_words: String::new(),
        id,
        kind,
        running: false,
        error: error.into(),
        report: None,
        head_seq: 0,
        reads_from: FENCE,
    }
}

/// A slot's press goes through the door — a session opened on the runtime
/// nobody drives, so the write is accepted and never starts — and is
/// written down with the hub under the id the door gave it: the row is
/// reached, the Commit button waits, and the page draws again
/// (`press_told` → `move_paths` → `pressed_ahead`).
#[test]
fn a_press_through_the_door_is_written_down_under_its_id() {
    let mut tab = tab();
    crate::hub::testkit::open_installed_tab(tab.tab_id);
    let seq = tab.staging_seq;
    tab.press_told(|tab| tab.move_paths(Side::Stage, vec!["a.txt".to_string()]));
    assert_eq!(tab.out_ids().len(), 1, "put on at the door");
    assert!(crate::hub::stage_ahead(tab.tab_id, |ahead| {
        ahead.reaches(Routing::Unstaged, "a.txt")
    }));
    assert!(tab.staging_unseen && tab.commit_waits);
    assert_ne!(tab.staging_seq, seq, "the page draws the press");
}

/// Commit waits from the press until every reader has drawn the status after
/// it — landed is not enough: until then the rows are the press's word — and
/// the page draws again as it opens (a diff waiting in place for its moved
/// file lands then, `RepoPage.followLanding`).
#[test]
fn commit_waits_until_the_screen_has_caught_up_with_a_press() {
    let mut tab = tab();
    press(&mut tab, STAGE, "a.txt");
    assert!(tab.staging_unseen);
    assert!(tab.commit_waits, "Commit waits on the press");
    tab.hear(vec![started(STAGE, K::Stage), answer(STAGE, K::Stage, "")]);
    assert!(
        tab.outs.borrow().unanswered_ids().is_empty(),
        "answered, the write is no longer waited on"
    );
    assert!(tab.commit_waits, "landed, its status not yet drawn");
    let seq = tab.staging_seq;
    every_reader_drew(&mut tab, AFTERWARDS);
    assert!(!tab.staging_unseen);
    assert!(!tab.commit_waits);
    assert_ne!(
        tab.staging_seq, seq,
        "the page draws again: the open diff follows now"
    );
}

/// The status a reader holds, of `a.txt` alone: untracked, which a stage
/// press moves asking no disk — with no session there is none to say whether
/// a tracked row is a folder (`hub::status_picture`) — or changed on both
/// sides, which the press leaves to the status.
fn held(moves: bool) -> WorktreeStatus {
    let item = if moves {
        StatusItem::Untracked {
            path: "a.txt".into(),
        }
    } else {
        StatusItem::Tracked {
            staged: 'M',
            unstaged: 'M',
            path: "a.txt".into(),
            orig_path: None,
        }
    };
    WorktreeStatus {
        items: vec![item],
        ..WorktreeStatus::default()
    }
}

/// A reader draws `base` with the presses over it, as the lists and the
/// counts do on the press's turn (`RepoPage.restage`), and the tab drains
/// what the hub queued for it. Answers whether a press moved a row.
fn reader_pictured(tab: &mut RepoTab, base: &WorktreeStatus) -> bool {
    let moved = crate::hub::status_picture(tab.tab_id, FENCE - 1, base, &[]).is_some();
    let told = crate::hub::testkit::tab_feed_drained(tab.tab_id);
    tab.hear(told);
    moved
}

/// The status read behind a landed press failed (`TabMsg::StatusUnread`),
/// and the press moved the row it names: Commit waits no more, the write
/// leaves the writes out though no settle has come (it settles at a status
/// that lands), and the press is still the hub's, so its row stays where it
/// went until a status lands.
#[test]
fn a_press_that_moved_its_row_lets_commit_go_when_its_status_failed() {
    let mut tab = tab();
    press(&mut tab, STAGE, "a.txt");
    assert!(reader_pictured(&mut tab, &held(true)));
    tab.hear(vec![started(STAGE, K::Stage), answer(STAGE, K::Stage, "")]);
    assert!(tab.commit_waits, "landed, its status not yet drawn");
    tab.hear(vec![TabMsg::StatusUnread { id: STAGE }]);
    assert!(!tab.staging_unseen);
    assert!(!tab.commit_waits);
    assert!(
        !tab.outs.borrow().any_moves_tree(),
        "the doors on the tree open with Commit"
    );
    assert!(
        crate::hub::stage_ahead(tab.tab_id, |ahead| ahead.unseen()),
        "the press stands until a status lands"
    );
    every_reader_drew(&mut tab, AFTERWARDS);
    assert!(!crate::hub::stage_ahead(tab.tab_id, |ahead| ahead.unseen()));
}

/// A press that left its row to the status keeps Commit waiting past the
/// failed read, and its write stays out: the row shows nothing of the press.
/// The next status that lands lets it go.
#[test]
fn a_press_that_left_its_row_keeps_commit_waiting_when_its_status_failed() {
    let mut tab = tab();
    press(&mut tab, STAGE, "a.txt");
    assert!(!reader_pictured(&mut tab, &held(false)));
    tab.hear(vec![started(STAGE, K::Stage), answer(STAGE, K::Stage, "")]);
    tab.hear(vec![TabMsg::StatusUnread { id: STAGE }]);
    assert!(tab.staging_unseen && tab.commit_waits);
    assert!(tab.outs.borrow().any_moves_tree(), "out until its settle");
    every_reader_drew(&mut tab, AFTERWARDS);
    assert!(!tab.staging_unseen && !tab.commit_waits);
}

/// A reader drawing the press over a status it moves nothing in, after the
/// failure let Commit go, has Commit wait again: the hub tells the tab on
/// its feed, as it does of a press let go.
#[test]
fn a_picture_that_leaves_the_row_after_the_failure_has_commit_wait_again() {
    let mut tab = tab();
    press(&mut tab, STAGE, "a.txt");
    reader_pictured(&mut tab, &held(true));
    tab.hear(vec![
        answer(STAGE, K::Stage, ""),
        TabMsg::StatusUnread { id: STAGE },
    ]);
    assert!(!tab.commit_waits);
    reader_pictured(&mut tab, &held(false));
    assert!(tab.staging_unseen && tab.commit_waits);
}

/// A refused press goes with its answer: Commit waits no more.
#[test]
fn a_refused_press_lets_commit_go_at_its_answer() {
    let mut tab = tab();
    press(&mut tab, STAGE, "a.txt");
    tab.hear(vec![
        started(STAGE, K::Stage),
        answer(STAGE, K::Stage, LOCKED),
    ]);
    assert!(!tab.staging_unseen);
    assert!(!tab.commit_waits);
    assert_eq!(tab.refusals().len(), 1, "the refusal is the page's to tell");
}

/// Two presses: Commit waits until the screen has caught up with both.
#[test]
fn commit_waits_on_every_press_standing() {
    let mut tab = tab();
    press(&mut tab, STAGE, "a.txt");
    press(&mut tab, NEXT, "b.txt");
    tab.hear(vec![answer(STAGE, K::Stage, "")]);
    every_reader_drew(&mut tab, AFTERWARDS);
    assert!(tab.commit_waits, "the second is still out");
    tab.hear(vec![answer_at(NEXT, AFTERWARDS + 1)]);
    assert!(tab.commit_waits, "landed, its status not yet drawn");
    every_reader_drew(&mut tab, AFTERWARDS + 1);
    assert!(!tab.commit_waits);
}

/// A write another model asked for (a restore off the discard record) sets
/// the tab settling from its acceptance — the door puts it on the writes out
/// the two share (`hub::ask`) —, and the Commit button waits on it as the
/// tab hears of it (`TabMsg::OutsMoved`).
#[test]
fn a_write_asked_by_another_model_is_out_from_its_acceptance() {
    let mut tab = tab();
    assert!(!tab.settling(), "it was settled before");
    tab.outs.borrow_mut().out(NEXT, None);
    assert!(tab.settling());
    tab.hear(vec![TabMsg::OutsMoved]);
    assert!(tab.commit_waits);
    tab.hear(vec![answer(NEXT, K::Stage, "")]);
    assert!(!tab.commit_waits);
}

/// The Commit button waits on every write out besides that may move the
/// tree or HEAD — queued ones too, which no count of running writes sees —
/// and on a tab stood elsewhere until its new session answers. A write
/// whose footprint it heard and that touches neither leaves it be; one whose
/// footprint it never heard may move anything.
#[test]
fn the_commit_button_waits_on_writes_out_beyond_the_stage_presses() {
    let mut tab = tab();
    let fetch = Footprint::of([Scope::AllTracking, Scope::Tags, Scope::all_far_tags()]);
    tab.hear(vec![
        TabMsg::WriteFootprint {
            id: FETCH,
            footprint: fetch,
        },
        started(FETCH, K::Fetch),
    ]);
    assert!(!tab.commit_waits, "a fetch moves neither the tree nor HEAD");
    tab.hear(vec![answer(FETCH, K::Fetch, "")]);
    tab.hear(vec![started(NEXT + 10, K::Fetch)]);
    assert!(tab.commit_waits, "a write whose footprint was never heard");
    tab.hear(vec![answer(NEXT + 10, K::Fetch, "")]);
    assert!(!tab.commit_waits);
    assert!(
        tab.outs.borrow().unanswered_ids().is_empty(),
        "answered, no longer waited on"
    );
    // Their reads land (`settle_heard`'s posted call, made by hand): one
    // still unread as the tab stands elsewhere would wait for the read made
    // there (`ops::Outs::close_all_elsewhere`).
    tab.settle_drained(FETCH);
    tab.settle_drained(NEXT + 10);

    // Accepted and queued behind another write: not running, still out. A
    // commit let in now would carry its work. Put on as the door puts it
    // (`hub::ask`): on the tab's writes out, then heard of.
    tab.outs
        .borrow_mut()
        .out(NEXT, Some(Footprint::of([Scope::Tree])));
    tab.hear(vec![TabMsg::OutsMoved]);
    assert_eq!(tab.busy_count, 0, "nothing has started");
    assert!(tab.commit_waits);

    // It runs on in the worktree left, whose tree is not the one stood in
    // (`ops::Outs::close_all_elsewhere`).
    stand_elsewhere(&mut tab);
    assert!(tab.commit_waits, "standing in another worktree");
    stand_ends(&mut tab);
    assert!(
        !tab.commit_waits,
        "the old worktree's tree is not this one's"
    );
    assert_eq!(tab.out_ids(), [NEXT], "out until git answers it");
}

/// An amend reads whether HEAD's commit is on a remote already (its
/// `already pushed` tag): a push out holds it until the push settles, past
/// git's answer — the tag is read again only with the rest — and leaves a
/// plain commit be.
#[test]
fn an_amend_waits_for_a_push_until_it_settles() {
    use platitude_core::remote::TrackingRef;
    let mut tab = tab();
    let push = Footprint::of([
        Scope::Tracking(TrackingRef::listed("origin/main")),
        Scope::Published,
    ]);
    tab.hear(vec![
        TabMsg::WriteFootprint {
            id: FETCH,
            footprint: push,
        },
        started(FETCH, K::Push),
    ]);
    assert!(!tab.commit_waits, "a plain commit reads no remote");
    tab.amend_in_view(true);
    assert!(
        tab.commit_waits,
        "an amend reads whether HEAD's commit is pushed"
    );
    tab.hear(vec![answer(FETCH, K::Push, "")]);
    assert!(tab.commit_waits, "answered, the reads behind it still out");
    // What the call `settle_heard` posts runs: the drains carrying its reads
    // have run.
    tab.hear(vec![TabMsg::WriteSettled { id: FETCH }]);
    tab.settle_drained(FETCH);
    assert!(!tab.commit_waits, "settled: the tag is read again");
}

/// git's answer to a write of a session that went is the page's only at
/// the read the session standing makes for it (`Outs::unanswered`): the
/// Commit button and the diff's marks wait until `TabMsg::ReadFor`'s
/// posted call runs ([`RepoTab::read_for_heard`] — no QObject here to post
/// it, so the call is made by hand), whose answer has QML told.
#[test]
fn a_gone_sessions_write_holds_the_commit_until_the_read_for_it_lands() {
    const GONE: u64 = NEXT + 20;
    let mut tab = tab();
    tab.outs
        .borrow_mut()
        .out(GONE, Some(Footprint::of([Scope::Tree])));
    tab.hear(vec![TabMsg::OutsMoved]);
    assert!(tab.commit_waits);
    // The session goes; git answers; the standing one reads for it
    // (`hub::prune_closed`).
    tab.outs.borrow_mut().close_all();
    tab.outs.borrow().finished().note(GONE);
    assert_eq!(tab.outs.borrow_mut().prune_closed(true), [GONE]);
    assert!(tab.commit_waits, "answered, the read for it not landed");
    assert!(tab.diff_writes_out, "nor have the diff's marks");
    assert!(tab.settle_drained(GONE), "something `changed` covers moved");
    assert!(!tab.commit_waits, "landed: the page's own");
    assert!(!tab.diff_writes_out);
    assert!(tab.out_ids().is_empty());
}

/// The belt under the buttons that take the index whole: a commit, the
/// details pane's amend of HEAD, a stash or an operation's `--continue`
/// asked while a press stands never reaches
/// the door — the run's watch stays armed, where the door (no session here)
/// would turn it down. A way out that takes no index goes on, and once the
/// screen has caught up a commit goes to the door again.
#[test]
fn a_write_that_takes_the_index_is_turned_away_while_a_press_stands() {
    let mut tab = tab();
    press(&mut tab, STAGE, "a.txt");
    let reached = |tab: &mut RepoTab, ask: &dyn Fn(&mut RepoTab)| {
        assert!(tab.write_watch.arm("probe").is_none());
        ask(tab);
        tab.write_watch.stage() == "turned-down"
    };
    assert!(!reached(&mut tab, &|tab| tab.commit_from_fields(
        "s".into(),
        String::new(),
        false,
        false
    )));
    assert!(!reached(&mut tab, &|tab| {
        assert!(!tab.reword_from_fields("0".repeat(40), "s".into(), String::new()));
    }));
    assert!(!reached(&mut tab, &|tab| tab.stash_push(String::new())));
    assert!(!reached(&mut tab, &|tab| tab.settle_operation(
        "continue".into(),
        "rebase",
        1,
        String::new()
    )));
    assert!(
        reached(&mut tab, &|tab| tab.settle_operation(
            "abort".into(),
            "rebase",
            1,
            String::new()
        )),
        "a way out that takes no index"
    );

    tab.hear(vec![answer(STAGE, K::Stage, "")]);
    every_reader_drew(&mut tab, AFTERWARDS);
    assert!(reached(&mut tab, &|tab| tab.commit_from_fields(
        "s".into(),
        String::new(),
        false,
        false
    )));
}

/// Stood in another worktree, a press of the old session waits on nothing:
/// its answer and its status went with that session.
#[test]
fn standing_elsewhere_lets_a_press_go() {
    let mut tab = tab();
    press(&mut tab, STAGE, "a.txt");
    stand_elsewhere(&mut tab);
    assert!(
        !crate::hub::stage_ahead(tab.tab_id, |ahead| ahead.unseen()),
        "the hub let go of the old session's press"
    );
    stand_ends(&mut tab);
    assert!(!tab.staging_unseen);
    assert!(!tab.commit_waits);
}

/// A hunk of the open diff as the pane presses it.
fn spot(bucket: Routing, path: &str, hunk: usize) -> Spot {
    Spot {
        bucket,
        path: path.into(),
        orig_path: String::new(),
        at: crate::encode::PartAt { hunk, line: None },
        fingerprint: 0xaaaa,
        whole: false,
    }
}

/// A hunk of the open diff through the door: written down under the door's
/// id, for the rows and for the diff (`ops::StageAhead::asked_part`) — the
/// row's marks wait, Commit waits on the index git is writing, and the page
/// draws again on the press's turn.
#[test]
fn a_hunk_through_the_door_moves_at_the_press() {
    let mut tab = tab();
    crate::hub::testkit::open_installed_tab(tab.tab_id);
    let seq = tab.staging_seq;
    let (went, moved) = tab.stage_chosen(spot(Routing::Unstaged, "a.txt", 1));
    assert!(went && moved);
    assert_ne!(tab.staging_seq, seq, "the page draws the part");
    assert_eq!(tab.staging_moving, ["a.txt"]);
    assert!(tab.staging_unseen && tab.ahead_unseen && tab.commit_waits);
    let parts = crate::hub::diff_parts(tab.tab_id, "unstaged:a.txt", 0xaaaa);
    assert_eq!(parts.len(), 1, "the open diff draws the hunk taken out");
    assert_eq!((parts[0].part.hunk, parts[0].part.line), (1, None));
}

/// A part of an untracked file's diff is marked intent-to-add first: its row
/// and its diff are git's to say, and nothing is drawn ahead.
#[test]
fn a_part_of_an_untracked_file_is_left_to_git() {
    let mut tab = tab();
    crate::hub::testkit::open_installed_tab(tab.tab_id);
    let (went, _) = tab.stage_chosen(spot(Routing::Untracked, "new.txt", 0));
    assert!(went);
    assert!(!tab.ahead_unseen && !tab.staging_unseen);
}

/// Chosen rows discarded go at the press; one of the disk alone holds
/// nothing Commit takes, a staged one does.
#[test]
fn a_discard_through_the_door_moves_at_the_press_and_holds_commit_only_for_the_index() {
    let mut tab = tab();
    crate::hub::testkit::open_installed_tab(tab.tab_id);
    tab.pending_paths = vec!["unstaged:a.txt".into()];
    assert!(tab.discard_chosen_rows(), "the rows QML reads moved");
    assert!(
        tab.ahead_unseen,
        "the row is the press's word until the status"
    );
    assert!(
        !tab.staging_unseen,
        "the disk alone: Commit, the stash, Save and `--continue` take no part of it"
    );
    assert!(crate::hub::stage_ahead(tab.tab_id, |ahead| {
        ahead.reaches(Routing::Unstaged, "a.txt")
    }));

    tab.pending_paths = vec!["staged:b.txt".into()];
    assert!(tab.discard_chosen_rows());
    assert!(tab.staging_unseen, "back to HEAD: git writes the index");
}
