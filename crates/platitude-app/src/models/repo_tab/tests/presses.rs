//! A press through its slot against the door its button reads: the gate the
//! slot asks through (`hub::ask`) and the door the page asks by word
//! (`RepoTab.doorWaits`) or by its own question hold under the same writes
//! out, and let the press go under the same. A hub is installed with one tab
//! whose session stands on the runtime nobody drives (`hub::testkit`), so a
//! write its gate lets through is accepted and never starts; one write out
//! stands in front, meeting one scope at a time.
//!
//! Not walked here: a plan's run and a restore, asked by models of their own
//! (`RebasePlanModel::queue_run`, `DiscardModel`) through one door each
//! (`Door::Plan`, `Door::Recover`), named once in the ask itself — a press
//! from here would need those models' asks opened to this module, for one
//! constant —, and the press that opens the worktree a branch is out in
//! (`Door::OpenHolder`), which sends no write: no gate of `hub::ask` stands
//! behind it. The word each is asked by is held by
//! `tests::holds::every_door_is_asked_by_one_road`.

use platitude_core::branch::CheckoutTarget;
use platitude_core::footprint::{Footprint, Scope};
use platitude_core::remote::{HeadPush, TrackedBranch, TrackingRef};

use super::super::*;
use super::drain_inputs::standing_on;

/// The write out in front of every press, by an id no session gives.
const PROBE: u64 = u64::MAX - 1;
const OID: &str = "0123456789abcdef0123456789abcdef01234567";
/// Another stash entry than the one the presses name.
const OTHER: &str = "89abcdef0123456789abcdef0123456789abcdef";

/// Each kind of scope a write out can name, one at a time — HEAD on `main`,
/// the branch the presses name `side`, the stash entry they name `OID` and
/// another, `OTHER`.
fn scopes() -> Vec<Scope> {
    vec![
        Scope::Tree,
        Scope::Head,
        Scope::BranchOut,
        Scope::Operation,
        Scope::BranchTip("main".into()),
        Scope::BranchTip("side".into()),
        Scope::BranchConfig("main".into()),
        Scope::BranchConfig("side".into()),
        Scope::Branches,
        Scope::Tracking(TrackingRef::listed("origin/main")),
        Scope::Tracking(TrackingRef::listed("origin/side")),
        Scope::AllTracking,
        Scope::Published,
        Scope::Tag("v1".into()),
        Scope::Tags,
        Scope::all_far_tags(),
        Scope::far_tags_on("origin"),
        Scope::Stash,
        Scope::StashEntry(platitude_core::Oid::from_hex(OID.as_bytes()).expect("an oid")),
        Scope::StashEntry(platitude_core::Oid::from_hex(OTHER.as_bytes()).expect("an oid")),
        Scope::Worktrees,
        Scope::WorktreeState,
        Scope::Remotes,
        Scope::ToolConfig,
    ]
}

/// A tab on the installed hub's one tab, open, HEAD drawn on `main` —
/// tracking `origin/main` as its status read it —, and one write out under
/// `scope`.
fn tab_under(scope: &Scope) -> RepoTab {
    use platitude_core::remote::{HeadBranch, StatusPush, UpstreamKeys};
    let tab_id = crate::hub::testkit::installed_tab();
    crate::hub::testkit::open_installed_tab(tab_id);
    let main = HeadPush::Read(HeadBranch {
        name: "main".into(),
        upstream: Some("origin/main".into()),
        status: StatusPush {
            upstream_keys: UpstreamKeys {
                remote: Some("origin".into()),
                merge: Some("refs/heads/main".into()),
            },
            ..StatusPush::default()
        },
        ..HeadBranch::default()
    });
    crate::hub::tree_drawn(tab_id, standing_on("main"), main);
    let tab = RepoTab {
        tab_id,
        state: "open".into(),
        outs: crate::hub::outs_of(tab_id).expect("the installed tab"),
        ..RepoTab::default()
    };
    tab.outs
        .borrow_mut()
        .out(PROBE, Some(Footprint::of([scope.clone()])));
    tab
}

/// One press, the question its button asks, and what each is called.
struct Pair {
    what: &'static str,
    waits: fn(&RepoTab) -> bool,
    press: fn(&mut RepoTab),
}

fn pairs() -> Vec<Pair> {
    local_pairs()
        .into_iter()
        .chain(branch_pairs())
        .chain(remote_pairs())
        .collect()
}

/// The presses that write here: the stash, the tree, a commit, a reword.
fn local_pairs() -> Vec<Pair> {
    vec![
        Pair {
            what: "stash: the band's push",
            waits: |tab| tab.door_waits_for("stash", ""),
            press: |tab| tab.stash_push(String::new()),
        },
        Pair {
            what: "stash: the chosen files",
            waits: |tab| tab.door_waits_for("stash", ""),
            press: |tab| {
                tab.pending_paths = vec!["a.txt".to_string()];
                tab.stash_chosen_paths(String::new());
            },
        },
        Pair {
            what: "stash: pop",
            waits: |tab| tab.door_waits_for("stash-entry", OID),
            press: |tab| {
                tab.stash_pop(OID.into(), "label".into());
            },
        },
        Pair {
            what: "stash: apply",
            waits: |tab| tab.door_waits_for("stash-entry", OID),
            press: |tab| tab.stash_apply(OID.into()),
        },
        Pair {
            what: "tree: a stopped operation's way out",
            waits: |tab| tab.door_waits_for("tree", ""),
            press: |tab| tab.settle_operation("abort".into()),
        },
        Pair {
            what: "reword",
            waits: |tab| tab.door_waits_for("reword", ""),
            press: |tab| {
                tab.reword_from_fields(OID.into(), "subject".into(), String::new());
            },
        },
        Pair {
            what: "commit",
            waits: |tab| tab.commit_gate_holds(false),
            press: |tab| tab.commit_from_fields("subject".into(), String::new(), false, false),
        },
    ]
}

/// The presses on a branch here: a switch, a name, a delete.
fn branch_pairs() -> Vec<Pair> {
    vec![
        Pair {
            what: "switch",
            waits: |tab| tab.door_waits_for("switch", "side"),
            press: |tab| {
                tab.move_head(
                    Some(CheckoutTarget::Branch {
                        name: "side".into(),
                    }),
                    false,
                );
            },
        },
        Pair {
            what: "switch to a remote branch",
            waits: |tab| tab.switch_remote_waits_for("origin/side", "side"),
            press: |tab| {
                tab.move_head(
                    Some(CheckoutTarget::Create {
                        local: "side".into(),
                        at: platitude_core::Oid::from_hex_str(&"b".repeat(40))
                            .expect("an object name"),
                        reading: platitude_core::remote::TrackingRef::listed("origin/side"),
                    }),
                    false,
                );
            },
        },
        Pair {
            what: "move a branch onto a remote branch",
            waits: |tab| tab.switch_remote_waits_for("origin/side", "side"),
            press: |tab| {
                tab.branch_moved_onto("side".into(), "origin/side".into(), false, None);
            },
        },
        Pair {
            what: "branch-name: made and switched to",
            waits: |tab| tab.door_waits_for("branch-name", ""),
            press: |tab| {
                tab.branch_create("new".into(), String::new(), true);
            },
        },
        Pair {
            what: "delete-branch",
            waits: |tab| tab.door_waits_for("delete-branch", "side"),
            press: |tab| {
                tab.branch_delete("side".into(), false, OID);
            },
        },
    ]
}

/// The presses that talk to a remote.
fn remote_pairs() -> Vec<Pair> {
    vec![
        Pair {
            what: "delete-branch: here and over there",
            waits: |tab| tab.door_waits_for("delete-branch", "side"),
            press: |tab| {
                let owners = crate::models::nav::testkit::owners(&["origin"]);
                let target =
                    TrackedBranch::listed("origin/side", &owners).expect("a remote branch");
                tab.branch_delete_everywhere("side".into(), target, false, (OID, OID));
            },
        },
        Pair {
            what: "push: the toolbar's",
            waits: |tab| tab.door_waits_for("push", "origin/main"),
            press: |tab| tab.current_push(String::new(), String::new()),
        },
        Pair {
            what: "publish",
            waits: |tab| tab.publish_waits_for("side", "origin/side"),
            press: |tab| {
                tab.branch_publish("side".into(), "origin".into(), "side".into(), String::new());
            },
        },
    ]
}

/// Each press is held exactly where its button waits, under every scope a
/// write out can name: a slot whose gate is not its button's door —
/// another door, or none — goes red here.
#[test]
fn every_press_is_held_where_its_button_waits() {
    for pair in pairs() {
        let mut held_somewhere = false;
        for scope in scopes() {
            let mut tab = tab_under(&scope);
            let waits = (pair.waits)(&tab);
            let before = tab.out_ids().len();
            (pair.press)(&mut tab);
            let went = tab.out_ids().len() > before;
            assert_eq!(went, !waits, "{}: under {scope:?}", pair.what);
            held_somewhere |= waits;
        }
        assert!(held_somewhere, "{}: some write out holds it", pair.what);
    }
}

/// The band's fetch goes under every write out, as its button stands
/// pressable: it reads nothing off the screen (`Door::Fetch`).
#[test]
fn the_bands_fetch_goes_under_every_write_out() {
    for scope in scopes() {
        let mut tab = tab_under(&scope);
        assert!(!tab.door_waits_for("fetch", ""), "under {scope:?}");
        let before = tab.out_ids().len();
        tab.fetch_remote(String::new());
        assert_eq!(tab.out_ids().len(), before + 1, "under {scope:?}");
    }
}

/// The amend's Commit is held exactly where its button waits with the box
/// ticked (`amend_watched` — `Door::Commit { amend: true }`, which reads
/// whether HEAD was pushed besides what a commit takes).
#[test]
fn an_amend_is_held_where_its_button_waits() {
    let mut held_somewhere = false;
    for scope in scopes() {
        let mut tab = tab_under(&scope);
        tab.amend_watched = true;
        let waits = tab.commit_gate_holds(false);
        let before = tab.out_ids().len();
        tab.commit_from_fields("subject".into(), String::new(), true, false);
        assert_eq!(tab.out_ids().len() > before, !waits, "under {scope:?}");
        held_somewhere |= waits;
    }
    assert!(held_somewhere, "some write out holds it");
}

/// A new branch made and switched to answers whether its write went
/// (`RepoTab.createBranch`): the graph's question stays up on a `false`
/// (`RepoPage.answerRowAsk`).
#[test]
fn a_new_branch_answers_whether_its_write_went() {
    let mut held_somewhere = false;
    for scope in scopes() {
        let mut tab = tab_under(&scope);
        let before = tab.out_ids().len();
        let answered = tab.branch_create("new".into(), String::new(), true);
        assert_eq!(answered, tab.out_ids().len() > before, "under {scope:?}");
        held_somewhere |= !answered;
    }
    assert!(held_somewhere, "some write out holds it");
}

/// A branch's delete reads the upstream git measures `--delete` against off
/// the branches as the sidebar drew them (`ops_delete::delete_door`): a
/// write on another remote branch holds it while the listing has not read
/// the branch — any upstream, the safe side — and leaves it be once the
/// listing names the upstream; a write on that upstream holds it.
#[test]
fn a_branchs_delete_reads_its_upstream_as_the_sidebar_drew_it() {
    let tracking = |short: &str| Scope::Tracking(TrackingRef::listed(short));
    let side = platitude_core::session::BranchItem {
        upstream: "origin/side".into(),
        ..crate::models::nav::testkit::local("side", false)
    };
    let drawn = std::sync::Arc::new(platitude_core::session::RefsSnapshot {
        locals: vec![side],
        ..platitude_core::session::RefsSnapshot::default()
    });
    let tab = tab_under(&tracking("origin/other"));
    assert!(
        tab.door_waits_for("delete-branch", "side"),
        "not read: any upstream"
    );
    crate::hub::refs_drawn(tab.tab_id, "branches", &drawn);
    assert!(
        !tab.door_waits_for("delete-branch", "side"),
        "its upstream is origin/side"
    );
    let tab = tab_under(&tracking("origin/side"));
    crate::hub::refs_drawn(tab.tab_id, "branches", &drawn);
    assert!(tab.door_waits_for("delete-branch", "side"));
}

/// The toolbar's push is held by a write on where it lands as the worktree
/// drew the upstream — `copy/main` under a renaming fetch refspec — and
/// let through by one on the default refspec's name for it
/// (`PushSpec::lands`, the door `push_pressed` asks through).
#[test]
fn the_toolbars_push_is_held_where_the_drawn_upstream_is_filed() {
    use platitude_core::remote::{HeadBranch, StatusPush, UpstreamKeys};
    for (out, held) in [("copy/main", true), ("origin/main", false)] {
        let mut tab = tab_under(&Scope::Tracking(TrackingRef::listed(out)));
        let main = HeadPush::Read(HeadBranch {
            name: "main".into(),
            upstream: Some("copy/main".into()),
            status: StatusPush {
                upstream_keys: UpstreamKeys {
                    remote: Some("origin".into()),
                    merge: Some("refs/heads/main".into()),
                },
                ..StatusPush::default()
            },
            ..HeadBranch::default()
        });
        crate::hub::tree_drawn(tab.tab_id, standing_on("main"), main);
        let before = tab.out_ids().len();
        tab.current_push(String::new(), String::new());
        assert_eq!(tab.out_ids().len() == before, held, "a write out on {out}");
    }
}

/// A force word its slots do not know is no push: one sent without it would
/// be another push than the one pressed (`RepoTab::push_force`). An
/// overwrite under no lease is no word they know (`remote::PushForce`).
#[test]
fn a_push_goes_under_the_force_words_it_knows_alone() {
    for (force, goes) in [
        ("", true),
        ("lease", true),
        ("force", false),
        ("leese", false),
    ] {
        let mut tab = tab_under(&Scope::ToolConfig);
        let before = tab.out_ids().len();
        tab.current_push(force.into(), String::new());
        assert_eq!(tab.out_ids().len() > before, goes, "{force:?}");
    }
}

/// A press acting on HEAD holds its write to HEAD where the worktree drew
/// it (`RepoTab::head_seen`, `TreeStanding::head_seen`): the branch and its
/// commit, or detached the commit alone.
#[test]
fn a_press_on_head_holds_to_head_as_the_worktree_drew_it() {
    use platitude_core::session::HeadSeen;
    let tab = tab_under(&Scope::ToolConfig);
    let at = platitude_core::Oid::from_hex(OID.as_bytes()).ok();
    let mut on_main = standing_on("main");
    on_main.head_oid = OID.into();
    crate::hub::tree_drawn(tab.tab_id, on_main.clone(), HeadPush::NoBranch);
    assert_eq!(tab.head_seen(), HeadSeen::on("main", at));
    let detached = platitude_core::offers::TreeStanding {
        detached: true,
        ..on_main
    };
    crate::hub::tree_drawn(tab.tab_id, detached, HeadPush::NoBranch);
    assert_eq!(tab.head_seen(), HeadSeen::on("", at));
}

/// The stop `write` holds to, `None` where it names none.
fn stop_of(write: Write) -> Option<platitude_core::integrate::StopSeen> {
    match write {
        Write::Tree(
            TreeWrite::Commit { stop, .. }
            | TreeWrite::StageAll { stop }
            | TreeWrite::StageConflicted { stop }
            | TreeWrite::UnstageAll { stop }
            | TreeWrite::CheckoutLeavingOperation { stop, .. },
        )
        | Write::History(HistoryWrite::Reword { stop, .. })
        | Write::Stash(StashWrite::Push { stop, .. }) => Some(stop),
        Write::Tree(TreeWrite::CheckoutMovingBranch { leaving, .. }) => leaving,
        Write::History(HistoryWrite::Resolve { seen, .. }) => Some(seen),
        _ => None,
    }
}

/// Every press git would have act on a stopped operation on screen — the
/// Commit button's, the save of HEAD's message, `Stage all`, `Mark all
/// resolved`, `Unstage all`, a stash, a way out of the exit card's, either
/// move that puts the operation down first — sends its write held to the stop
/// as the worktree drew it (`RepoTab::stop_seen`). A move that was not asked
/// to put one down names none.
#[test]
fn a_press_on_a_stop_holds_to_it_as_the_worktree_drew_it() {
    use platitude_core::integrate::{Continuation, StopSeen};
    let tab = tab_under(&Scope::ToolConfig);
    let stop = StopSeen::of("rebase", 2, OID.into());
    crate::hub::stop_drawn(tab.tab_id, stop.clone());
    let commit = |amend| Write::from(tab.commit_write("subject", "", amend, false));
    let switch = |leaving| {
        let side = CheckoutTarget::Branch {
            name: "side".into(),
        };
        Write::from(tab.move_write(side, leaving))
    };
    let branch_move = |leaving| {
        Write::from(tab.branch_move_write("side".into(), "origin/side".into(), leaving, None))
    };
    let held = [
        ("commit", commit(false)),
        ("amend", commit(true)),
        (
            "HEAD's message",
            tab.reword_write("subject".into())(
                platitude_core::Oid::from_hex_str(OID).expect("an id"),
                tab.head_seen(),
            )
            .into(),
        ),
        (
            "stage everything",
            tab.all_write(crate::ops::Side::Stage).into(),
        ),
        ("mark the conflicts resolved", tab.resolved_write().into()),
        (
            "unstage everything",
            tab.all_write(crate::ops::Side::Unstage).into(),
        ),
        (
            "stash everything",
            tab.stash_write(String::new(), Vec::new()).into(),
        ),
        (
            "stash the chosen files",
            tab.stash_write(String::new(), vec!["a.txt".into()]).into(),
        ),
        ("a way out", tab.way_out(Continuation::Skip).into()),
        ("switch, leaving it", switch(true)),
        ("move a branch, leaving it", branch_move(true)),
    ];
    for (press, write) in held {
        assert_eq!(stop_of(write), Some(stop.clone()), "{press}");
    }
    let unasked = [
        ("switch", switch(false)),
        ("move a branch", branch_move(false)),
    ];
    for (press, write) in unasked {
        assert_eq!(stop_of(write), None, "{press}");
    }
}

/// A press of another model's (`hub::ask_pressed` — a plan's run, a
/// restore) reaches the tab on the feed as the tab drains it: out from the
/// ask, waited on as the press asked (`TabMsg::Pressed`), and let go at its
/// own answer.
#[test]
fn a_press_another_model_made_is_waited_on_through_the_feed_until_its_answer() {
    use platitude_core::OperationKind as K;
    let mut tab = tab_under(&Scope::ToolConfig);
    let push = platitude_core::session::StashWrite::Push {
        message: String::new(),
        options: platitude_core::stash::PushOptions::default(),
        paths: Vec::new(),
        stop: platitude_core::integrate::StopSeen::default(),
    };
    let id = crate::hub::ask_pressed(
        tab.tab_id,
        crate::hub::Gate::Open,
        push,
        crate::ops::Asked::PlanRun,
    )
    .expect("accepted")
    .id
    .as_u64();
    assert!(tab.out_ids().contains(&id), "out from the ask");
    assert!(!tab.doors_held(), "not heard of yet");
    tab.hear(crate::hub::testkit::tab_feed_drained(tab.tab_id));
    assert!(tab.doors_held(), "waited on as the press asked");
    tab.hear(vec![super::drain_inputs::answered(id, K::Rebase, "")]);
    assert!(!tab.doors_held(), "its own answer lets it go");
}

/// …and turned away while the tab is in a stand (`hub::Stand`), as the
/// tab's own presses are — from the page forgetting the worktree it leaves
/// until the one stood in has drawn where HEAD is and its session opened.
#[test]
fn a_press_another_model_made_waits_out_the_stand() {
    let tab = tab_under(&Scope::ToolConfig);
    let press = || {
        crate::hub::ask_pressed(
            tab.tab_id,
            crate::hub::Gate::Open,
            platitude_core::session::StashWrite::Push {
                message: String::new(),
                options: platitude_core::stash::PushOptions::default(),
                paths: Vec::new(),
                stop: platitude_core::integrate::StopSeen::default(),
            },
            crate::ops::Asked::PlanRun,
        )
    };
    crate::hub::tree_forgotten(
        tab.tab_id,
        platitude_core::offers::TreeStanding::default(),
        HeadPush::NoBranch,
    );
    assert!(press().is_none(), "turned away in the stand");
    let mut on_main = standing_on("main");
    on_main.head_oid = OID.into();
    crate::hub::tree_drawn(tab.tab_id, on_main, HeadPush::NoBranch);
    assert!(press().is_none(), "HEAD drawn, its session not open yet");
    crate::hub::stand_opened(tab.tab_id);
    assert!(press().is_some(), "taken once it is open and drawn");
}

/// Stood in another worktree whose session opened and whose read then
/// failed (`TabMsg::ReadFailed`): the page lets its doors go — HEAD may never
/// be drawn —, and the press they show goes through, the tab's own and
/// another model's. What the page shows waiting and what the hub turns away
/// are one answer (`hub::stands_down`).
#[test]
fn a_stand_let_go_of_on_a_failed_read_takes_the_press_its_doors_show() {
    let push = || platitude_core::session::StashWrite::Push {
        message: String::new(),
        options: platitude_core::stash::PushOptions::default(),
        paths: Vec::new(),
        stop: platitude_core::integrate::StopSeen::default(),
    };
    let mut tab = tab_under(&Scope::ToolConfig);
    // The product's order: the page forgets the worktree it leaves, then
    // the hub lets its session go (`RepoPage.leaveWorktree`,
    // `TabsModel::stand_at`).
    tab.forget_the_worktree();
    crate::hub::tree_forgotten(
        tab.tab_id,
        platitude_core::offers::TreeStanding::default(),
        HeadPush::NoBranch,
    );
    assert_eq!(
        Hub::with(|hub| hub.restand_tab(tab.tab_id, std::path::PathBuf::from("elsewhere"))),
        Some(true)
    );
    tab.hear(vec![TabMsg::Opened {
        title: "repo".into(),
        path: "elsewhere".into(),
        refs_as_files: true,
    }]);
    assert!(tab.standing, "open, its HEAD not drawn yet");
    assert!(tab.door_waits_for("stash", ""));
    assert!(
        tab.ask_session(Gate::Door(Door::Stash), push()).is_none(),
        "turned away in the stand"
    );
    tab.hear(vec![TabMsg::ReadFailed {
        op: "status".into(),
        own_words: String::new(),
        command: String::new(),
        quiet: false,
    }]);
    assert!(!tab.standing, "the stand is let go of");
    assert!(!tab.door_waits_for("stash", ""), "the door shows no wait");
    assert!(
        tab.ask_session(Gate::Door(Door::Stash), push()).is_some(),
        "the tab's own press goes through the door it shows"
    );
    assert!(
        crate::hub::ask_pressed(tab.tab_id, Gate::Open, push(), crate::ops::Asked::PlanRun)
            .is_some(),
        "and another model's"
    );
}

/// The `-D` a refused plain delete turned its row into goes through its
/// door, which that refusal no longer holds: git refuses `-d` before it
/// deletes anything (`Outs::turned_down_untouched`). Anything else out
/// that meets the door holds it.
#[test]
fn the_force_delete_after_a_refusal_waits_on_others_alone() {
    use platitude_core::OperationKind as K;
    const REFUSED: u64 = 77;
    let refused_under = |scope: &Scope| {
        let mut tab = tab_under(scope);
        tab.outs.borrow_mut().out(
            REFUSED,
            Some(Footprint::of([
                Scope::BranchTip("side".into()),
                Scope::BranchConfig("side".into()),
            ])),
        );
        tab.arm_branch_delete("side", Some(REFUSED));
        tab.hear(vec![super::drain_inputs::answered(
            REFUSED,
            K::Branch,
            "error: the branch 'side' is not fully merged",
        )]);
        tab
    };
    let mut tab = refused_under(&Scope::Stash);
    let before = tab.out_ids().len();
    tab.branch_delete("side".into(), true, OID);
    assert_eq!(tab.out_ids().len(), before + 1, "the -D goes");

    let mut tab = refused_under(&Scope::BranchTip("side".into()));
    let before = tab.out_ids().len();
    tab.branch_delete("side".into(), true, OID);
    assert_eq!(
        tab.out_ids().len(),
        before,
        "another write on the branch holds it"
    );
}

/// A delete with no commit to hold its name to asks nothing: the commit
/// the row showed is what the write holds to as its turn comes
/// (`session::writes::held`), and a pair with either of its two missing
/// runs neither half.
#[test]
fn a_delete_with_no_commit_to_hold_to_is_turned_away() {
    let mut tab = tab_under(&Scope::Stash);
    let before = tab.out_ids().len();
    tab.branch_delete("side".into(), true, "");
    tab.tag_delete("v1".into(), "not an object");
    let owners = crate::models::nav::testkit::owners(&["origin"]);
    let target = TrackedBranch::listed("origin/side", &owners).expect("a remote branch");
    tab.branch_delete_everywhere("side".into(), target.clone(), true, (OID, ""));
    tab.branch_delete_everywhere("side".into(), target, true, ("", OID));
    let far = || platitude_core::remote::RemoteTag {
        remote: "origin".into(),
        tag: "v1".into(),
    };
    tab.tag_delete_everywhere(far(), (OID, ""));
    tab.tag_delete_everywhere(far(), ("", OID));
    assert_eq!(tab.out_ids().len(), before, "nothing was asked");

    tab.tag_delete("v1".into(), OID);
    tab.tag_delete_everywhere(far(), (OID, OID));
    assert_eq!(tab.out_ids().len(), before + 2, "held to a commit, they go");
}
