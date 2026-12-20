//! The worktrees that would not open, through the hub (`hub::refusals`): what
//! keeps one refused and what lets it go, and the word each move of them is
//! told to the worktrees' list by.
use super::super::testkit::installed_tab;
use super::super::*;
use platitude_core::worktrees::WorktreeEntry;

/// The entry git prints for a worktree at `path` that stands whole.
fn listed(path: &str) -> WorktreeEntry {
    let line = format!("worktree {path}\0detached\0\0");
    let mut entries =
        platitude_core::worktrees::parse_worktrees(line.as_bytes()).expect("a listing");
    let mut entry = entries.remove(0);
    entry.main = false;
    entry
}

/// The entry of a worktree at `path` whose `.git` is gone, its folder
/// standing.
fn without_dot_git(path: &str) -> WorktreeEntry {
    WorktreeEntry {
        prunable: true,
        ..listed(path)
    }
}

/// Whether the worktrees' list is to read the refusals again, the word taken
/// off its feed.
fn told(id: i32) -> bool {
    let feeds = Hub::with(|hub| hub.feeds(id)).flatten();
    !feeds.expect("the tab").refusals.drain().is_empty()
}

#[test]
fn a_worktree_refused_is_kept_until_it_opens_and_each_move_is_told() {
    let id = installed_tab();
    worktree_refused(id, r"C:\work\Topic", NOT_A_WORKTREE);
    assert!(told(id));
    assert_eq!(
        refusals_of(id).why("C:/work/topic"),
        Some(NOT_A_WORKTREE),
        "one folder, however it is spelled"
    );
    worktree_refused(id, "C:/work/topic", NOT_A_WORKTREE);
    assert!(!told(id), "nothing moved");

    worktree_opened(id, "C:/work/topic");
    assert!(told(id));
    assert_eq!(refusals_of(id), Refusals::default());
    worktree_opened(id, "C:/work/other");
    assert!(!told(id), "nothing moved");
}

#[test]
fn a_listing_lets_go_of_the_worktrees_it_no_longer_names() {
    let id = installed_tab();
    for path in ["C:/work/kept", "C:/work/pruned"] {
        worktree_refused(id, path, NOT_A_WORKTREE);
    }
    let left = worktrees_drawn(id, &[listed("C:/work/kept")]);
    assert_eq!(left.why("C:/work/kept"), Some(NOT_A_WORKTREE));
    assert_eq!(left.why("C:/work/pruned"), None);
    assert_eq!(left, refusals_of(id));
}

/// git looks for the folder itself, but for a locked worktree's and the
/// repository's own: there the press is all that knows it is gone.
#[test]
fn a_folder_said_to_be_gone_is_the_listings_to_say_where_git_looks() {
    let id = installed_tab();
    for path in ["C:/work/seen", "C:/work/locked", "C:/work/own"] {
        worktree_refused(id, path, FOLDER_GONE);
    }
    let locked = WorktreeEntry {
        locked: true,
        ..listed("C:/work/locked")
    };
    let own = WorktreeEntry {
        main: true,
        ..listed("C:/work/own")
    };
    let left = worktrees_drawn(id, &[own, listed("C:/work/seen"), locked]);
    assert_eq!(left.why("C:/work/seen"), None);
    assert_eq!(left.why("C:/work/locked"), Some(FOLDER_GONE));
    assert_eq!(left.why("C:/work/own"), Some(FOLDER_GONE));
}

/// git looks for a worktree's `.git`: a listing without it speaks of the
/// folder as it stands now, in the refusal's place.
#[test]
fn a_listing_without_the_worktrees_dot_git_answers_for_it() {
    for why in [NOT_A_WORKTREE, "timed-out", FOLDER_GONE] {
        let id = installed_tab();
        worktree_refused(id, "C:/work/topic", why);
        let listing = [without_dot_git("C:/work/topic")];
        assert_eq!(worktrees_drawn(id, &listing).why("C:/work/topic"), None);
    }
}

/// One refused while it is listed without its `.git`: the next listing that
/// has it whole has seen it back.
#[test]
fn a_worktree_mended_since_it_was_refused_is_whole_again() {
    let id = installed_tab();
    worktrees_drawn(id, &[without_dot_git("C:/work/topic")]);
    worktree_refused(id, "C:/work/topic", NOT_A_WORKTREE);
    assert_eq!(
        refusals_of(id).why("C:/work/topic"),
        Some(NOT_A_WORKTREE),
        "newer than the listing"
    );
    let left = worktrees_drawn(id, &[listed("C:/work/topic")]);
    assert_eq!(left.why("C:/work/topic"), None);

    // Refused over a listing that has it whole, which saw nothing wrong: no
    // later one like it says otherwise.
    worktree_refused(id, "C:/work/topic", NOT_A_WORKTREE);
    let left = worktrees_drawn(id, &[listed("C:/work/topic")]);
    assert_eq!(left.why("C:/work/topic"), Some(NOT_A_WORKTREE));
}
