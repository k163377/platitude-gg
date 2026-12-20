//! A bucket list draws the status it holds with the stage presses still out
//! over it (`ops::StageAhead`, the hub's): the rows a press moves at once,
//! drawn again as the presses move (`restage_files`), and the reading the
//! list draws written down for a press to be let go on (`take_status_feed`).
//! A hub is installed on the test's thread with one tab and no session — no
//! disk to ask whether a path is a folder, so the presses here are whole
//! buckets', which ask none (`ops::stage_ahead::picture_of`).

use std::sync::Arc;

use super::super::testkit::*;
use super::*;
use crate::ops::{Reach, Reader, Side};

const STAGE_ALL: u64 = 7;
/// Status stamps either side of the write's end.
const FENCE: u64 = 41;
const AFTERWARDS: u64 = 42;

/// A file changed on one side, one on both, one untracked.
fn pending() -> platitude_core::status::WorktreeStatus {
    platitude_core::status::WorktreeStatus {
        items: vec![
            tracked('.', 'M', "b.txt"),
            tracked('M', 'M', "c.txt"),
            platitude_core::status::StatusItem::Untracked {
                path: "u.txt".to_string(),
            },
        ],
        ..Default::default()
    }
}

/// The same after `git add --all`.
fn all_staged() -> platitude_core::status::WorktreeStatus {
    platitude_core::status::WorktreeStatus {
        items: vec![
            tracked('M', '.', "b.txt"),
            tracked('M', '.', "c.txt"),
            tracked('A', '.', "u.txt"),
        ],
        ..Default::default()
    }
}

fn unstaged_list(tab: i32) -> NavSectionModel {
    let mut model = worktree(
        "unstaged",
        Source::files(platitude_core::status::WorktreeStatus::default()),
    );
    model.tab_id = tab;
    model
}

fn status_msg(
    status: platitude_core::status::WorktreeStatus,
    looked: u64,
) -> crate::hub::StatusMsg {
    crate::hub::StatusMsg {
        status: status.into(),
        head_seq: 1,
        looked,
        op_state: platitude_core::opstate::OpState::default(),
        progress: None,
        sides: platitude_core::conflict::Sides::default(),
        op_message: String::new(),
        op_commits: String::new(),
        merge_tool: String::new(),
        push: Some(platitude_core::remote::StatusPush::default()),
        eol_marks: Arc::new(Vec::new()),
        lfs_needed: 0,
        not_copied: Arc::new(Vec::new()),
        lfs_stuck: Arc::new(Vec::new()),
        stop: platitude_core::integrate::RebaseStop::default(),
    }
}

/// The press moves the rows only the row decides on the list's next
/// drawing, a file changed on both sides waiting for the status; refused,
/// the press goes and the rows come back on the drawing after.
#[test]
fn a_list_draws_a_bucket_press_over_its_status_and_again_as_it_goes() {
    let tab = crate::hub::testkit::installed_tab();
    let mut unstaged = unstaged_list(tab);
    unstaged.draw_status(pending().into(), Arc::new(Vec::new()));
    assert!(unstaged.holds("unstaged", "b.txt"));

    assert!(crate::hub::stage_ahead(tab, |ahead| {
        ahead.asked(Side::Stage, Reach::All, Some(STAGE_ALL))
    }));
    assert!(unstaged.restage_files(), "the press moved rows");
    assert!(!unstaged.holds("unstaged", "b.txt"));
    assert!(unstaged.holds("staged", "b.txt"));
    assert!(
        unstaged.holds("staged", "u.txt"),
        "an untracked file is added"
    );
    assert!(
        unstaged.holds("unstaged", "c.txt"),
        "a file changed on both sides waits for the status"
    );

    assert!(crate::hub::stage_ahead(tab, |ahead| {
        ahead.answered(STAGE_ALL, true, 0)
    }));
    assert!(unstaged.restage_files(), "refused, the rows come back");
    assert!(unstaged.holds("unstaged", "b.txt"));
    assert!(!unstaged.holds("staged", "b.txt"));
}

/// A landed press is let go once every reader has drawn a status past the
/// write — this list's drawing is one of them, written down as it takes
/// the status off its feed. That status is drawn as git reported it.
#[test]
fn the_reading_a_list_takes_is_what_lets_a_landed_press_go() {
    let tab = crate::hub::testkit::installed_tab();
    let mut unstaged = unstaged_list(tab);
    let feed = Arc::new(crate::hub::Feed::default());
    unstaged.status_feed = Some(Arc::clone(&feed));
    feed.push(status_msg(pending(), FENCE - 1));
    assert!(unstaged.take_status_feed());

    crate::hub::stage_ahead(tab, |ahead| {
        ahead.asked(Side::Stage, Reach::All, Some(STAGE_ALL))
    });
    crate::hub::stage_ahead(tab, |ahead| ahead.answered(STAGE_ALL, false, FENCE));
    for reader in [Reader::Conflicts, Reader::Staged, Reader::Counts] {
        crate::hub::status_drawn(tab, reader, AFTERWARDS);
    }
    assert!(
        crate::hub::stage_ahead(tab, |ahead| ahead.unseen()),
        "this list has not drawn the status after the write"
    );

    feed.push(status_msg(all_staged(), AFTERWARDS));
    assert!(unstaged.take_status_feed());
    assert!(
        !crate::hub::stage_ahead(tab, |ahead| ahead.unseen()),
        "let go on this list's drawing"
    );
    assert!(
        unstaged.holds("staged", "c.txt"),
        "git's own word on the rows"
    );
    assert!(!unstaged.holds("unstaged", "c.txt"));
}

/// The section `name` of a tab's sidebar, wired as `attach` wires it.
fn attached_section(tab: i32, name: &str) -> NavSectionModel {
    let feeds = crate::hub::Hub::with(|hub| hub.feeds(tab)).flatten();
    let feeds = feeds.expect("the tab's feeds");
    let mut model = section(name, Source::default());
    model.tab_id = tab;
    let hiding = match name {
        "tags" => {
            model.refs_feed = Some(Arc::clone(&feeds.refs_tags));
            &feeds.hiding[4]
        }
        "worktrees" => {
            model.worktrees_feed = Some(Arc::clone(&feeds.worktrees));
            model.refusals_feed = Some(Arc::clone(&feeds.refusals));
            &feeds.hiding[2]
        }
        _ => {
            model.stash_feed = Some(Arc::clone(&feeds.stash));
            &feeds.hiding[3]
        }
    };
    model.hiding_feed = Some(Arc::clone(hiding));
    model.drain();
    model
}

/// The session moves the rules ahead of the listing that shows why
/// (`session::hidden`): a tag git has renamed is hidden by its new name
/// while the section still has the old one. A section takes them with the
/// listing of its own rows, whatever list comes before it.
#[test]
fn a_section_takes_the_rules_with_its_own_listing() {
    let tab = crate::hub::testkit::installed_tab();
    crate::hub::testkit::open_installed_tab(tab);
    let mut stashes = attached_section(tab, "stashes");
    let mut tags = attached_section(tab, "tags");
    let hides = |model: &NavSectionModel| model.hiding.hides("refs/tags/new");

    crate::hub::with_session(tab, |session| session.toggle_hiding("refs/tags/new", []));
    let feeds = crate::hub::Hub::with(|hub| hub.feeds(tab)).flatten();
    let feeds = feeds.expect("the tab's feeds");
    feeds.stash.push(crate::hub::StashList {
        entries: Vec::new(),
        looked: 1,
    });
    stashes.drain();
    tags.drain();
    assert!(hides(&stashes) && !hides(&tags));
    feeds.refs_tags.push(crate::hub::RefsMsg::Snapshot {
        snapshot: Arc::default(),
        looked: 2,
    });
    tags.drain();
    assert!(hides(&tags));
}

/// A press on an eye is every list's to hear, with no listing to come.
#[test]
fn a_press_on_an_eye_reaches_every_section() {
    let tab = crate::hub::testkit::installed_tab();
    crate::hub::testkit::open_installed_tab(tab);
    let mut stashes = attached_section(tab, "stashes");
    let mut tags = attached_section(tab, "tags");
    crate::hub::toggle_hiding(tab, "refs/tags/v1", &[]);
    for list in [&mut stashes, &mut tags] {
        list.drain();
        assert!(list.hiding.hides("refs/tags/v1"));
    }
}

/// The row says what git has seen last: a worktree refused for its `.git`
/// and its folder deleted since is gone, as a press on it would say.
#[test]
fn a_refused_worktrees_row_follows_the_listing_that_finds_its_folder_gone() {
    let tab = crate::hub::testkit::installed_tab();
    let mut worktrees = attached_section(tab, "worktrees");
    let feeds = crate::hub::Hub::with(|hub| hub.feeds(tab)).flatten();
    let feeds = feeds.expect("the tab's feeds");
    let topic = || worktree_entry("C:/work/topic", Some("topic"), None);
    let mut list = |entry| {
        feeds.worktrees.push(crate::hub::WorktreeList {
            entries: vec![entry],
            looked: 1,
        });
        worktrees.drain();
        says(&worktrees, 0, Role::WontOpen)
    };
    crate::hub::worktree_refused(tab, "C:/work/topic", crate::hub::NOT_A_WORKTREE);
    assert_eq!(list(topic()), crate::hub::NOT_A_WORKTREE);

    let gone = platitude_core::worktrees::WorktreeEntry {
        prunable: true,
        folder_gone: true,
        ..topic()
    };
    assert_eq!(list(gone), crate::hub::FOLDER_GONE);
    assert_eq!(list(topic()), "", "and put back, it is whole");
}

/// Refused where it was asked for, a worktree's row says why with no listing
/// to come — whatever git's listing says of its state —, and no longer once
/// it opens.
#[test]
fn a_worktrees_row_says_why_it_would_not_open_until_it_opens() {
    let tab = crate::hub::testkit::installed_tab();
    let mut worktrees = attached_section(tab, "worktrees");
    let feeds = crate::hub::Hub::with(|hub| hub.feeds(tab)).flatten();
    let locked = platitude_core::worktrees::WorktreeEntry {
        locked: true,
        ..worktree_entry("C:/work/topic", Some("topic"), None)
    };
    feeds
        .expect("the tab's feeds")
        .worktrees
        .push(crate::hub::WorktreeList {
            entries: vec![worktree_entry("C:/work/repo", Some("main"), None), locked],
            looked: 1,
        });
    worktrees.drain();
    let said = |model: &NavSectionModel| [0, 1].map(|row| says(model, row, Role::WontOpen));
    assert_eq!(said(&worktrees), ["", ""]);

    crate::hub::worktree_refused(tab, "C:/work/topic", crate::hub::NOT_A_WORKTREE);
    worktrees.drain();
    assert_eq!(said(&worktrees), ["", crate::hub::NOT_A_WORKTREE]);
    assert_eq!(
        says(&worktrees, 1, Role::Change),
        "LOCKED",
        "what can be done to it stays the listing's to say"
    );

    crate::hub::worktree_opened(tab, "C:/work/topic");
    worktrees.drain();
    assert_eq!(said(&worktrees), ["", ""]);
}
