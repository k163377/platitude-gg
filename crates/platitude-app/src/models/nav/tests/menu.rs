//! Tests of what a ref's menu reads off the sections beside its row
//! (`row_lead`), and the record its card stands on (`CardRecord`).

use super::super::testkit::*;
use super::super::*;
use platitude_core::menu::Placing;
use platitude_core::offers::{Leads, TagDeleteHeld};
use platitude_core::remote::Owning;
use platitude_core::worktrees::{Keeper, WorktreeEntry};

/// The window stands in the repository's own worktree, stopped part-way
/// through a rebase of `main`; another worktree has `topic` out, and one
/// stands on no branch.
fn worktrees() -> NavSectionModel {
    let mut model = section(
        "worktrees",
        Source::Worktrees {
            list: vec![
                worktree_entry("C:/work/repo", None, Some(("main", Keeper::Rebase))),
                worktree_entry("C:/work/other", Some("topic"), None),
                worktree_entry("C:/work/loose", None, None),
            ],
            current: "c:/work/repo".to_string(),
        },
    );
    model.arrange();
    model
}

/// The lead of the row `full` of `kind` landing on the local branch
/// `local`, its menu opened on no worktree.
fn lead(model: &NavSectionModel, kind: &str, full: &str, local: &str) -> RowLead {
    let reach = RowReach {
        local: local.into(),
        ..RowReach::default()
    };
    model.row_lead(kind, full, reach, "")
}

/// A branch's row and a remote branch's lead to the worktree holding the
/// local branch they land on, named as its WORKTREES row is — one record,
/// asked once, whichever entrance raised the menu. The WORKTREE card stands
/// on the branch's holder, never on a remote row's: that row only leads
/// there.
#[test]
fn a_branch_row_leads_to_the_worktree_holding_its_local_branch() {
    let model = worktrees();
    let topic = lead(&model, "branch", "topic", "topic");
    assert_eq!(
        topic,
        RowLead {
            kind: "branch".into(),
            full: "topic".into(),
            reach: RowReach {
                local: "topic".into(),
                ..RowReach::default()
            },
            leads: Leads::Holder,
            path: "C:/work/other".into(),
            called: model.name_of_worktree("C:/work/other"),
            home: false,
            card: model.worktree_of("C:/work/other"),
            card_here: false,
            card_changed: false,
            placing: Placing::Beside { taken: false },
            place: model.new_worktree("topic"),
        }
    );
    assert!(topic.card.is_some() && topic.place.is_some());
    let remote = lead(&model, "remote", "origin/topic", "topic");
    assert_eq!(
        (remote.leads, remote.path.as_str(), remote.full.as_str()),
        (Leads::Holder, "C:/work/other", "origin/topic")
    );
    assert_eq!(remote.card, None, "no WORKTREE card off a remote row");
    assert_eq!(lead(&model, "branch", "free", "free").leads, Leads::Nowhere);
    assert_eq!(RowLead::from_map(&topic.to_map()), Some(topic));
}

/// A rebase stopped in this window's own tree holds its branch with no
/// other holder listed: the row leads nowhere — the stop is HEAD's
/// reading's to say (`TreeStanding::kept`), and the remote row's too.
#[test]
fn a_branch_a_rebase_here_holds_leads_nowhere() {
    let model = worktrees();
    let main = lead(&model, "branch", "main", "main");
    assert_eq!((main.leads, main.path.as_str()), (Leads::Nowhere, ""));
    assert_eq!(
        lead(&model, "remote", "origin/main", "main").leads,
        Leads::Nowhere
    );
}

/// A branch out in this window's own worktree — kept here by a stopped
/// rebase, as with HEAD on it — stands its WORKTREE card on this worktree,
/// as that worktree's own row does: the same branch has the same rows from
/// either entrance. It still leads nowhere.
#[test]
fn a_branch_out_here_stands_its_card_on_this_worktree() {
    let model = worktrees();
    let main = lead(&model, "branch", "main", "main");
    assert_eq!(
        (
            main.leads,
            main.path.as_str(),
            main.card.map(|card| card.full),
            main.card_here
        ),
        (Leads::Nowhere, "", Some("C:/work/repo".to_string()), true)
    );
    assert_eq!(lead(&model, "branch", "free", "free").card, None);
}

/// A worktree on no branch leads to itself, unless the window stands in it
/// — the path folded as the session spells it. Its WORKTREE card stands on
/// it either way, saying whether the tab stands in it.
#[test]
fn a_worktree_row_leads_to_itself_unless_the_tab_is_in_it() {
    let model = worktrees();
    let loose = lead(&model, "worktree", "C:/work/loose", "");
    assert_eq!(
        (
            loose.leads,
            loose.path.as_str(),
            loose.home,
            loose.card.map(|card| card.full),
            loose.card_here
        ),
        (
            Leads::Itself,
            "C:/work/loose",
            false,
            Some("C:/work/loose".to_string()),
            false
        )
    );
    assert_eq!(
        lead(&model, "worktree", "C:\\work\\repo", "").leads,
        Leads::Nowhere
    );
    let own = lead(&model, "worktree", "C:/work/repo", "");
    assert_eq!(
        (own.card.map(|card| card.full), own.card_here),
        (Some("C:/work/repo".to_string()), true)
    );
}

/// The worktree a menu was opened on is the one its WORKTREE card stands on,
/// over the one holding the row's branch.
#[test]
fn the_worktree_a_menu_was_opened_on_is_its_cards() {
    let model = worktrees();
    let reach = RowReach {
        local: "topic".into(),
        ..RowReach::default()
    };
    let lead = model.row_lead("branch", "topic", reach, "C:/work/loose");
    assert_eq!(
        (lead.path.as_str(), lead.card.map(|card| card.full)),
        ("C:/work/other", Some("C:/work/loose".to_string())),
        "it still leads to the holder"
    );
}

/// What the refs say of a row comes off the section that shows it, whole:
/// the local branch it lands on and whether that one is listed — a remote
/// row's, there or not yet; a branch's own —, and the commit a remote row
/// shows. A row of another kind lands on none.
#[test]
fn a_rows_reach_says_whether_the_local_branch_it_lands_on_is_listed() {
    let snapshot = Arc::new(platitude_core::session::RefsSnapshot {
        locals: vec![local("main", true)],
        remotes: vec![remote("origin/feat"), remote("origin/main")],
        remote_names: vec!["origin".into()],
        owners: owners(&["origin"]),
        ..Default::default()
    });
    let remotes = section("remotes", Source::Remotes(Arc::clone(&snapshot)));
    let branches = section("branches", Source::Locals(snapshot));
    let reach = |model: &NavSectionModel, kind: &str, full: &str| {
        (*model.reach_of(kind.into(), full.into())).clone()
    };
    assert_eq!(
        reach(&remotes, "remote", "origin/main"),
        RowReach {
            local: "main".into(),
            local_listed: true,
            owning: Owning::Branch,
            at: oid("b").to_hex(),
        }
    );
    let feat = reach(&remotes, "remote", "origin/feat");
    assert_eq!((feat.local.as_str(), feat.local_listed), ("feat", false));
    assert_eq!(
        reach(&branches, "branch", "main"),
        RowReach {
            local: "main".into(),
            local_listed: true,
            owning: Owning::Branch,
            at: String::new(),
        },
        "a branch row stands on its own commit"
    );
    let unborn = reach(&branches, "branch", "unborn");
    assert_eq!(
        (unborn.local.as_str(), unborn.local_listed),
        ("unborn", false)
    );
    assert_eq!(reach(&remotes, "tag", "main"), RowReach::default());
    assert_eq!(
        RowReach::from_map(&feat.to_map()),
        Some(feat),
        "handed on whole"
    );
}

/// A row that lands on no local branch has no place for a worktree of its
/// own, and a section that lists no worktrees leads nowhere.
#[test]
fn a_row_landing_on_no_branch_has_no_place_of_its_own() {
    let model = worktrees();
    let tag = lead(&model, "tag", "v1", "");
    assert_eq!((tag.leads, tag.place), (Leads::Nowhere, None));
    let branches = section("branches", Source::Locals(locals(Vec::new())));
    let unread = lead(&branches, "branch", "topic", "topic");
    assert_eq!(
        (unread.leads, unread.reach.local.as_str(), unread.placing),
        (Leads::Nowhere, "topic", Placing::Unread),
        "no worktree listing read: nothing known of where it goes"
    );
    assert_ne!(
        lead(&model, "branch", "topic", "topic").placing,
        Placing::Unread
    );
}

/// What the BRANCH card reads of its upstream comes in one record
/// (`card_of`): the reading and its commit, the upstream it is
/// configured with, and the far side core reads off the same row. An
/// upstream here has a commit the plain delete is measured against and no
/// reading to lease a remote delete to. A row that is no local branch's
/// reads nothing over there, even where a local branch carries its name.
#[test]
fn a_branch_card_reads_its_upstream_off_one_record() {
    use platitude_core::offers::{BranchFar, Tracks};
    let mut reads = local("reads", false);
    reads.upstream = "origin/reads".into();
    reads.upstream_oid = Some(oid("b"));
    reads.upstream_drifted = true;
    let mut lost = local("lost", false);
    lost.upstream_gone = "origin/lost".into();
    let mut stacked = local("stacked", false);
    stacked.upstream_local = "reads".into();
    stacked.upstream_here = true;
    stacked.upstream_oid = Some(oid("a"));
    let mut list = vec![reads, lost, stacked, local("origin/reads", false)];
    list.sort_by(|a, b| a.short.cmp(&b.short));
    let snapshot = platitude_core::session::RefsSnapshot {
        locals: list,
        remote_names: vec!["origin".to_string()],
        ..Default::default()
    };
    let mut model = section("branches", Source::Locals(Arc::new(snapshot)));
    model.arrange();
    let card = |kind: &str, name: &str| model.card_record(kind, name, String::new(), "");

    assert_eq!(
        card("branch", "reads"),
        Some(CardRecord::Branch(BranchUpstream {
            far: Some(BranchFar {
                tracks: Tracks::Drifted,
                has_remote: true,
                ahead: 0,
            }),
            counterpart: "origin/reads".to_string(),
            counterpart_oid: oid("b").to_hex(),
            upstream: "origin/reads".to_string(),
            upstream_here: false,
            upstream_oid: oid("b").to_hex(),
        }))
    );
    assert_eq!(
        card("branch", "lost"),
        Some(CardRecord::Branch(BranchUpstream {
            far: Some(BranchFar {
                tracks: Tracks::Gone,
                has_remote: true,
                ahead: 0,
            }),
            upstream: "origin/lost".to_string(),
            ..BranchUpstream::default()
        })),
        "gone: no reading to name or lease to, an upstream to take off"
    );
    assert_eq!(
        card("branch", "stacked"),
        Some(CardRecord::Branch(BranchUpstream {
            far: Some(BranchFar {
                tracks: Tracks::Here,
                has_remote: true,
                ahead: 0,
            }),
            counterpart: String::new(),
            counterpart_oid: String::new(),
            upstream: "reads".to_string(),
            upstream_here: true,
            upstream_oid: oid("a").to_hex(),
        })),
        "on a branch here: no reading to name or lease to, a commit to measure against"
    );
    assert_eq!(
        card("remote", "origin/reads"),
        Some(CardRecord::Branch(BranchUpstream::default())),
        "a remote branch's row, whatever local branch carries its name"
    );
    assert!(
        matches!(card("tag", "reads"), Some(CardRecord::Tag(_))),
        "a tag's row stands on its menu"
    );
    assert_eq!(
        card("stash", &oid("c").to_hex()),
        None,
        "a row with no card"
    );
}

/// What `GitFacts.menuOn` reads off the record a card hands it as it was
/// read: its far side, whichever model's record it is (`CardRecord`). The
/// two commits here are two, as no row with a reading has them, so one
/// taken for the other shows.
#[test]
fn a_cards_record_is_read_as_its_far_side() {
    use platitude_core::offers::{BranchFar, FarSide, TagFar, TagSides, Tracks};
    let far = BranchFar {
        tracks: Tracks::Together,
        has_remote: true,
        ahead: 1,
    };
    let upstream = BranchUpstream {
        far: Some(far),
        counterpart: "origin/main".to_string(),
        counterpart_oid: oid("b").to_hex(),
        upstream: "main".to_string(),
        upstream_here: true,
        upstream_oid: oid("a").to_hex(),
    };
    let read = |map: &qtbridge::qtbridge_type_lib::QVariantMap| {
        CardRecord::from_map(map).map(|card| card.far())
    };
    assert_eq!(read(&upstream.to_map()), Some(FarSide::Branch(far)));
    assert_eq!(
        CardRecord::from_map(&upstream.to_map()),
        Some(CardRecord::Branch(upstream.clone())),
        "handed back whole"
    );
    let named = |key| crate::encode::field::<String>(&upstream.to_map(), key);
    assert_eq!(
        named("remoteCounterpartOid"),
        Some(oid("b").to_hex()),
        "what the menu leases a remote delete to"
    );
    assert_eq!(
        named("upstreamOid"),
        Some(oid("a").to_hex()),
        "what the menu measures the plain delete against"
    );
    assert_eq!(
        read(&BranchUpstream::default().to_map()),
        Some(FarSide::Unread),
        "a row that is no local branch's"
    );
    let tag = TagFar {
        sides: Some(TagSides::Both),
        push_remote: "origin".to_string(),
        held_back: TagDeleteHeld::Drifted,
    };
    let menu = TagMenu {
        reach: "origin".to_string(),
        far: tag.clone(),
        ..TagMenu::default()
    };
    assert_eq!(read(&menu.to_map()), Some(FarSide::Tag(tag)));
}

/// `undefined` is a row with no card, which reads nothing over there.
#[test]
fn nothing_handed_is_no_card() {
    use crate::encode::Optional;
    use qtbridge::QVariantConvertible;
    let none = Optional::<CardRecord>::none();
    let back =
        <Optional<CardRecord> as QVariantConvertible>::try_from_qvariant(&none.to_qvariant());
    assert!(back.is_some_and(|back| back.is_none()));
}

/// Where the worktrees' listing leaves a new worktree nowhere to go, the
/// row's lead says why: a bare repository's listing names no worktree of
/// its own, and one whose own is at the root of a disk (here `C:/`) has
/// nothing beside it (`worktrees_nowhere`); elsewhere it goes beside that
/// one.
#[test]
fn a_rows_lead_says_why_a_new_worktree_has_nowhere_to_go() {
    use platitude_core::menu::Nowhere;
    let placing = |list: Vec<WorktreeEntry>, current: &str| {
        let mut model = section(
            "worktrees",
            Source::Worktrees {
                list,
                current: current.to_string(),
            },
        );
        model.arrange();
        lead(&model, "branch", "topic", "topic").placing
    };
    let linked = worktree_entry("C:/work/wt", Some("main"), None);
    assert_eq!(
        placing(vec![linked], "c:/work/wt"),
        Placing::Nowhere(Nowhere::Bare)
    );
    let at_root = WorktreeEntry {
        main: true,
        ..worktree_entry("C:/", Some("main"), None)
    };
    assert_eq!(
        placing(vec![at_root], "c:/"),
        Placing::Nowhere(Nowhere::Root)
    );
    assert_eq!(
        placing(
            vec![worktree_entry("C:/work/repo", Some("main"), None)],
            "c:/work/repo"
        ),
        Placing::Beside { taken: false }
    );
}

/// A remote row's press lands on the local branch git names for it and
/// makes it at the commit the row shows (`lead.at`), whoever owns the
/// reading — read off the same snapshot, as the menu and the press read it
/// (`RefMenuFacts.leadOf`). A reading no one remote owns
/// (`refs/remotes/gone/main`, its remote out of the config) lands on the
/// name past its first segment, as git names it; a row its remote owns on
/// the local branch of its name; one it fetches from no branch under
/// another name (`prs/12`, off `refs/pull/12/head`) on the branch git names
/// for it. Whether git sets it to track the reading is the owners' to
/// decide after the move (`branch::track`).
#[test]
fn a_remote_rows_press_makes_its_local_branch_at_the_commit_it_shows() {
    use platitude_core::branch::CheckoutTarget;
    use platitude_core::offers::{SwitchAction, SwitchTarget, TreeStanding, switch_action};
    let origin = platitude_core::remote::Remote {
        name: "origin".into(),
        fetch: vec![
            "+refs/heads/*:refs/remotes/origin/*".into(),
            "+refs/pull/*/head:refs/remotes/prs/*".into(),
        ],
        ..Default::default()
    };
    let at = |short: &str, digit: &str| platitude_core::session::BranchItem {
        oid: oid(digit),
        ..remote(short)
    };
    let remotes = section(
        "remotes",
        Source::Remotes(Arc::new(platitude_core::session::RefsSnapshot {
            remotes: vec![
                at("gone/main", "c"),
                at("origin/feat", "d"),
                at("prs/12", "e"),
            ],
            remote_names: vec!["origin".into()],
            owners: platitude_core::remote::Owners::of_remotes(&[origin]),
            ..Default::default()
        })),
    );
    let worktrees = worktrees();
    let tree = TreeStanding {
        branch: "main".into(),
        ..TreeStanding::default()
    };
    let lead = |full: &str| {
        let reach = remotes.reach_of("remote".to_string(), full.to_string());
        (*worktrees.lead_of("remote".to_string(), full.to_string(), reach, String::new())).clone()
    };
    let pressed = |lead: &RowLead| {
        let action = switch_action(
            SwitchTarget::from_words(&lead.kind, &lead.reach.local),
            &tree,
            lead.leads == Leads::Holder,
            lead.reach.local_listed,
        );
        let at = platitude_core::Oid::from_hex_str(&lead.reach.at).ok();
        (action, action.checkout(&lead.full, &lead.reach.local, at))
    };
    let made = |full: &str, local: &str, at: &str| {
        (
            SwitchAction::Materialize,
            Some(CheckoutTarget::Create {
                local: local.into(),
                at: oid(at),
                reading: platitude_core::remote::TrackingRef::listed(full),
            }),
        )
    };

    let gone = lead("gone/main");
    assert_eq!(
        (gone.reach.local.as_str(), gone.reach.owning),
        ("main", Owning::Nobody)
    );
    assert_eq!(pressed(&gone), made("gone/main", "main", "c"));

    let feat = lead("origin/feat");
    assert_eq!(
        (feat.reach.local.as_str(), feat.reach.owning),
        ("feat", Owning::Branch)
    );
    assert_eq!(pressed(&feat), made("origin/feat", "feat", "d"));

    let pull = lead("prs/12");
    assert_eq!(
        (pull.reach.local.as_str(), pull.reach.owning),
        ("12", Owning::Ref)
    );
    assert_eq!(pressed(&pull), made("prs/12", "12", "e"));
    assert_eq!(
        remotes.branch_there_why("remote".to_string(), "prs/12".to_string()),
        "branchless",
        "no branch over there to rename"
    );
}
