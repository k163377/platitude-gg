//! Tests of what a ref's menu reads off the sections beside its row
//! (`row_lead`).

use super::super::testkit::*;
use super::super::*;
use platitude_core::menu::Placing;
use platitude_core::offers::Leads;
use platitude_core::remote::Owning;
use platitude_core::worktrees::{Keeper, KeptBranch, WorktreeEntry};

fn entry(path: &str, branch: Option<&str>, kept: Option<(&str, Keeper)>) -> WorktreeEntry {
    WorktreeEntry {
        path: path.to_string(),
        branch: branch.map(str::to_string),
        head_hex: None,
        bare: false,
        detached: branch.is_none(),
        locked: false,
        lock_reason: String::new(),
        prunable: false,
        prune_reason: String::new(),
        main: path.ends_with("repo"),
        stopped: false,
        kept: kept.map(|(branch, by)| KeptBranch {
            branch: branch.to_string(),
            by,
        }),
    }
}

/// The window stands in the repository's own worktree, stopped part-way
/// through a rebase of `main`; another worktree has `topic` out, and one
/// stands on no branch.
fn worktrees() -> NavSectionModel {
    let mut model = section(
        "worktrees",
        Source::Worktrees {
            list: vec![
                entry("C:/work/repo", None, Some(("main", Keeper::Rebase))),
                entry("C:/work/other", Some("topic"), None),
                entry("C:/work/loose", None, None),
            ],
            current: "c:/work/repo".to_string(),
        },
    );
    model.arrange();
    model
}

/// A branch's row and a remote branch's lead to the worktree holding the
/// local branch they land on, named as its WORKTREES row is — one record,
/// asked once, whichever entrance raised the menu. The WORKTREE card stands
/// on the branch's holder, never on a remote row's: that row only leads
/// there.
#[test]
fn a_branch_row_leads_to_the_worktree_holding_its_local_branch() {
    let model = worktrees();
    let topic = model.row_lead("branch", "topic", "topic", Owning::Nobody, "", "");
    assert_eq!(
        topic,
        RowLead {
            kind: "branch".into(),
            full: "topic".into(),
            local: "topic".into(),
            owning: Owning::Nobody,
            at: String::new(),
            leads: Leads::Holder,
            path: "C:/work/other".into(),
            called: model.name_of_worktree("C:/work/other"),
            home: false,
            card: model.worktree_of("C:/work/other"),
            card_here: false,
            placing: Placing::Beside { taken: false },
            place: model.new_worktree("topic"),
        }
    );
    assert!(topic.card.is_some() && topic.place.is_some());
    let remote = model.row_lead("remote", "origin/topic", "topic", Owning::Nobody, "", "");
    assert_eq!(
        (remote.leads, remote.path.as_str(), remote.full.as_str()),
        (Leads::Holder, "C:/work/other", "origin/topic")
    );
    assert_eq!(remote.card, None, "no WORKTREE card off a remote row");
    assert_eq!(
        model
            .row_lead("branch", "free", "free", Owning::Nobody, "", "")
            .leads,
        Leads::Nowhere
    );
    assert_eq!(RowLead::from_map(&topic.to_map()), Some(topic));
}

/// A rebase stopped in this window's own tree holds its branch with no
/// other holder listed: the row leads nowhere — the stop is HEAD's
/// reading's to say (`TreeStanding::kept`), and the remote row's too.
#[test]
fn a_branch_a_rebase_here_holds_leads_nowhere() {
    let model = worktrees();
    let main = model.row_lead("branch", "main", "main", Owning::Nobody, "", "");
    assert_eq!((main.leads, main.path.as_str()), (Leads::Nowhere, ""));
    assert_eq!(
        model
            .row_lead("remote", "origin/main", "main", Owning::Nobody, "", "")
            .leads,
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
    let main = model.row_lead("branch", "main", "main", Owning::Nobody, "", "");
    assert_eq!(
        (
            main.leads,
            main.path.as_str(),
            main.card.map(|card| card.full),
            main.card_here
        ),
        (Leads::Nowhere, "", Some("C:/work/repo".to_string()), true)
    );
    assert_eq!(
        model
            .row_lead("branch", "free", "free", Owning::Nobody, "", "")
            .card,
        None
    );
}

/// A worktree on no branch leads to itself, unless the window stands in it
/// — the path folded as the session spells it. Its WORKTREE card stands on
/// it either way, saying whether the tab stands in it.
#[test]
fn a_worktree_row_leads_to_itself_unless_the_tab_is_in_it() {
    let model = worktrees();
    let loose = model.row_lead("worktree", "C:/work/loose", "", Owning::Nobody, "", "");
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
        model
            .row_lead("worktree", "C:\\work\\repo", "", Owning::Nobody, "", "")
            .leads,
        Leads::Nowhere
    );
    let own = model.row_lead("worktree", "C:/work/repo", "", Owning::Nobody, "", "");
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
    let lead = model.row_lead(
        "branch",
        "topic",
        "topic",
        Owning::Nobody,
        "",
        "C:/work/loose",
    );
    assert_eq!(
        (lead.path.as_str(), lead.card.map(|card| card.full)),
        ("C:/work/other", Some("C:/work/loose".to_string())),
        "it still leads to the holder"
    );
}

/// A row that lands on no local branch names none, and a section that
/// lists no worktrees leads nowhere.
#[test]
fn only_a_branchy_row_lands_on_a_local_branch() {
    let model = worktrees();
    let tag = model.row_lead("tag", "v1", "v1", Owning::Nobody, "", "");
    assert_eq!((tag.leads, tag.local.as_str()), (Leads::Nowhere, ""));
    let branches = section("branches", Source::Locals(locals(Vec::new())));
    let lead = branches.row_lead("branch", "topic", "topic", Owning::Nobody, "", "");
    assert_eq!(
        (lead.leads, lead.local.as_str(), lead.placing),
        (Leads::Nowhere, "topic", Placing::Unread),
        "no worktree listing read: nothing known of where it goes"
    );
    assert_ne!(
        model
            .row_lead("branch", "topic", "topic", Owning::Nobody, "", "")
            .placing,
        Placing::Unread
    );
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
        model
            .row_lead("branch", "topic", "topic", Owning::Nobody, "", "")
            .placing
    };
    let linked = entry("C:/work/wt", Some("main"), None);
    assert_eq!(
        placing(vec![linked], "c:/work/wt"),
        Placing::Nowhere(Nowhere::Bare)
    );
    let at_root = WorktreeEntry {
        main: true,
        ..entry("C:/", Some("main"), None)
    };
    assert_eq!(
        placing(vec![at_root], "c:/"),
        Placing::Nowhere(Nowhere::Root)
    );
    assert_eq!(
        placing(
            vec![entry("C:/work/repo", Some("main"), None)],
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
        let local = remotes.landing_of("remote", full);
        let owning = remotes.owning("remote".to_string(), full.to_string());
        let at = remotes.oid_of_name(full.to_string());
        (*worktrees.lead_of(
            "remote".to_string(),
            full.to_string(),
            local,
            owning,
            at,
            String::new(),
        ))
        .clone()
    };
    let pressed = |lead: &RowLead| {
        let action = switch_action(
            SwitchTarget::from_words(&lead.kind, &lead.local),
            &tree,
            lead.leads == Leads::Holder,
            false,
        );
        let at = platitude_core::Oid::from_hex_str(&lead.at).ok();
        (action, action.checkout(&lead.full, &lead.local, at))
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
    assert_eq!((gone.local.as_str(), gone.owning), ("main", Owning::Nobody));
    assert_eq!(pressed(&gone), made("gone/main", "main", "c"));

    let feat = lead("origin/feat");
    assert_eq!((feat.local.as_str(), feat.owning), ("feat", Owning::Branch));
    assert_eq!(pressed(&feat), made("origin/feat", "feat", "d"));

    let pull = lead("prs/12");
    assert_eq!((pull.local.as_str(), pull.owning), ("12", Owning::Ref));
    assert_eq!(pressed(&pull), made("prs/12", "12", "e"));
    assert_eq!(
        remotes.branch_there_why("remote".to_string(), "prs/12".to_string()),
        "branchless",
        "no branch over there to rename"
    );
}
