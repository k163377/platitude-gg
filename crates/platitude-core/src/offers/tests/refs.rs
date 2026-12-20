//! The words a ref's row is read in, where its upstream stands, and what a
//! worktree's spaced second click does.

use super::super::*;

#[test]
fn a_branch_is_named_by_a_local_or_a_remote_row_alone() {
    for (word, branch) in [
        ("branch", true),
        ("remote", true),
        ("tag", false),
        ("stash", false),
        ("worktree", false),
    ] {
        assert_eq!(
            RefKind::from_word(word).map(RefKind::names_branch),
            Some(branch),
            "{word}"
        );
    }
}

#[test]
fn a_kind_word_nothing_answers_to_is_no_kind() {
    assert_eq!(RefKind::from_word("HEAD"), None);
    assert_eq!(RefKind::from_word(""), None);
    assert_eq!(RefKind::from_word("branch"), Some(RefKind::Branch));
    assert_eq!(
        RefKind::from_word("worktree"),
        Some(RefKind::Worktree),
        "the chip's word"
    );
}

#[test]
fn every_lead_reads_back_as_its_word() {
    for leads in [Leads::Nowhere, Leads::Holder, Leads::Itself] {
        assert_eq!(Leads::from_word(leads.word()), Some(leads));
    }
    assert_eq!(Leads::from_word("elsewhere"), None);
}

/// The colour the upstream's name wears: a remote reading, a branch here,
/// or the one HEAD is on — told by the tree the menu stands on, a gone
/// one by where it was configured.
#[test]
fn an_upstream_stands_where_its_configuration_and_the_tree_say() {
    let main = TreeStanding::on("main");
    assert_eq!(upstream_place("", false, &main), UpstreamPlace::None);
    assert_eq!(
        upstream_place("origin/feat", false, &main),
        UpstreamPlace::Remote
    );
    assert_eq!(upstream_place("main", true, &main), UpstreamPlace::Current);
    assert_eq!(upstream_place("release", true, &main), UpstreamPlace::Local);
    assert_eq!(
        upstream_place("main", true, &TreeStanding::detached()),
        UpstreamPlace::Local,
        "detached, no branch is the one HEAD is on"
    );
    assert_eq!(
        upstream_place("origin/main", true, &main),
        UpstreamPlace::Local,
        "a branch here may be called like a remote one"
    );
}

/// A worktree on no branch: the box opens on its folder, but on the
/// repository's own worktree nothing happens, and a lock, a gone folder or one
/// left without its `.git` says why instead.
#[test]
fn a_folder_is_renamed_unless_git_would_keep_it() {
    let of = |main, locked, prunable, folder_gone| {
        worktree_rename(main, locked, prunable, folder_gone).word()
    };
    assert_eq!(of(false, false, false, false), "box");
    assert_eq!(of(true, false, false, false), "", "git never moves it");
    assert_eq!(of(false, true, false, false), "locked");
    assert_eq!(of(false, false, true, true), "gone");
    assert_eq!(of(false, false, true, false), "not-a-worktree");
}
