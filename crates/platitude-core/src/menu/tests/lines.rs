//! What each row says it can do, read off the type alone: which subjects
//! have it, and the reasons it greys for, in the order its tip says them
//! ([`crate::menu::line`]) — and what a press sends besides
//! ([`Subject::switch_asks`], [`Subject::worktree_checkout`]). A branch's
//! upstream and its pull are `upstream`'s.

use super::testkit::*;
use crate::footprint::Footprint;
use crate::identity::Recordable;
use crate::menu::{
    Can, Facts, History, Nowhere, On, Placing, Row, RowWorktree, Subject, Why, WorktreeOut, lines,
    worktree_left,
};
use crate::offers::{
    BranchFar, FarSide, Leads, TagDeleteHeld, TagSides, Tracks, TreeStanding, WorktreeCheckout,
};
use crate::remote::{Owning, PushStanding};
use crate::worktrees::Keeper;

#[test]
fn a_branch_the_tab_is_not_on_has_every_row_of_a_branch_live() {
    let tree = on_main();
    let menu = said(&Subject {
        far: tracking(Tracks::Together, 0),
        ..row(BRANCH, "feat", &tree)
    });
    for row in [
        Row::BranchHere,
        Row::Reach,
        Row::Merge,
        Row::Rebase,
        Row::Pull,
        Row::Push,
        Row::DeleteBranch,
        Row::DeleteRemoteBranch,
        Row::DeleteBoth,
        Row::SetUpstream,
        Row::UnsetUpstream,
        Row::HideBranch,
        Row::WorktreeHere,
        Row::WorktreeAdd,
        Row::TagHere,
    ] {
        assert_eq!(at(&menu, row), LIVE, "{row:?}");
    }
    assert_eq!(menu.len(), 15, "and no other: {menu:?}");
}

#[test]
fn a_far_side_of_another_kind_reads_as_nothing_over_there() {
    let tree = on_main();
    let menu = said(&Subject {
        far: tag_far(TagSides::Both, "origin", TagDeleteHeld::No),
        ..row(BRANCH, "feat", &tree)
    });
    assert_eq!(at(&menu, Row::UnsetUpstream), None, "no upstream");
    assert_eq!(at(&menu, Row::Pull), None);
    assert_eq!(at(&menu, Row::DeleteRemoteBranch), None);
    assert_eq!(
        at(&menu, Row::SetUpstream),
        greyed(Why::NoRemote),
        "nor a remote to name one on"
    );
}

/// The branch HEAD is on, with no commits yet, keeps the rows it would have
/// with some, greyed where they need one: git has no ref to start on,
/// measure or bring in — the branch it is first.
#[test]
fn a_branch_with_no_commits_yet_keeps_its_rows_greyed() {
    let far = FarSide::Branch(BranchFar {
        has_remote: true,
        ..BranchFar::default()
    });
    let unborn = TreeStanding {
        head_oid: String::new(),
        ..TreeStanding::on("main")
    };
    let menu = said(&Subject {
        commit: None,
        far: far.clone(),
        ..row(BRANCH, "main", &unborn)
    });
    let born = TreeStanding::on("main");
    let with_commits = said(&Subject {
        far,
        ..row(BRANCH, "main", &born)
    });
    assert!(
        menu.keys().eq(with_commits.keys()),
        "{menu:?} against {with_commits:?}"
    );
    for row in [
        Row::BranchHere,
        Row::SetUpstream,
        Row::WorktreeHere,
        Row::TagHere,
    ] {
        assert_eq!(at(&menu, row), greyed(Why::NoCommitsYet), "{row:?}");
    }
    assert_eq!(at(&menu, Row::DeleteBranch), greyed(Why::OnThisBranch));
    assert_eq!(at(&menu, Row::WorktreeAdd), greyed(Why::OnThisBranch));
}

/// Another branch with no commits yet — out in another worktree, since one
/// with none is HEAD somewhere: no listing names it (it has no ref), so its
/// push answer is closed for good, and the rows that need a commit say that
/// rather than waiting for a read that will not come.
#[test]
fn a_branch_elsewhere_with_no_commits_yet_greys_for_its_missing_commit() {
    let tree = on_main();
    let menu = said(&Subject {
        commit: None,
        push: PushStanding::Closed,
        ..row(BRANCH, "topic", &tree)
    });
    for row in [Row::Merge, Row::Rebase, Row::Push] {
        assert_eq!(at(&menu, row), greyed(Why::NoCommitsYet), "{row:?}");
    }
}

#[test]
fn the_current_branch_moves_nowhere_and_keeps_its_name() {
    let tree = on_main();
    let menu = said(&Subject {
        commit: Some(oid(HEAD)),
        far: tracking(Tracks::Together, 0),
        ..row(BRANCH, "main", &tree)
    });
    for row in [Row::Reach, Row::Merge, Row::Rebase, Row::Push] {
        assert_eq!(at(&menu, row), None, "{row:?}: the tab is on it");
    }
    assert_eq!(at(&menu, Row::DeleteBranch), greyed(Why::OnThisBranch));
    assert_eq!(at(&menu, Row::DeleteBoth), greyed(Why::OnThisBranch));
    assert_eq!(
        at(&menu, Row::DeleteRemoteBranch),
        LIVE,
        "its reading goes on its own"
    );
    assert_eq!(at(&menu, Row::Pull), LIVE);
}

/// A branch's push row answers its standing arm by arm. Closed is no
/// answer at all — the listing still marks the branch as HEAD's while the
/// tree reads another, or does not name it yet —, so it greys rather than
/// sending with nothing asked of where the branch goes.
#[test]
fn a_push_row_answers_each_standing_and_greys_one_not_read() {
    let tree = on_main();
    for (push, can) in [
        (PushStanding::Closed, greyed(Why::Unread)),
        (PushStanding::Unborn, greyed(Why::NoCommitsYet)),
        (PushStanding::StaysHere, greyed(Why::StaysHere)),
        (PushStanding::Clean, greyed(Why::NothingToSend)),
        (PushStanding::Publish, LIVE),
        (PushStanding::Elsewhere, LIVE),
        (PushStanding::Ready, LIVE),
        (PushStanding::Behind, LIVE),
        (PushStanding::Diverged, LIVE),
    ] {
        let menu = said(&Subject {
            push,
            ..row(BRANCH, "topic", &tree)
        });
        assert_eq!(at(&menu, Row::Push), can, "{push:?}");
    }
}

#[test]
fn a_name_on_heads_commit_greys_merge_and_rebase() {
    let tree = on_main();
    for (kind, name) in [(BRANCH, "feat"), (REMOTE, "origin/feat"), (TAG, "v1")] {
        let menu = said(&Subject {
            commit: Some(oid(HEAD)),
            ..row(kind, name, &tree)
        });
        assert_eq!(at(&menu, Row::Merge), greyed(Why::SameCommit), "{kind:?}");
        assert_eq!(at(&menu, Row::Rebase), greyed(Why::SameCommit), "{kind:?}");
    }
}

/// A tag named as the branch the tab is on is a tag: it brings history in
/// as any tag does.
#[test]
fn a_tag_named_as_the_current_branch_is_a_tag() {
    let tree = on_main();
    let menu = said(&row(TAG, "main", &tree));
    assert_eq!(at(&menu, Row::Merge), LIVE);
    assert_eq!(at(&menu, Row::Rebase), LIVE);
}

#[test]
fn a_branch_out_in_another_worktree_leads_there_and_asks_nothing() {
    let tree = stopped(on_main());
    let held = Subject {
        leads: Leads::Holder,
        far: tracking(Tracks::Together, 0),
        ..row(BRANCH, "feat", &tree)
    };
    let menu = said(&held);
    assert_eq!(at(&menu, Row::Reach), LIVE, "`Open`: the row leads there");
    assert!(
        !held.switch_asks(),
        "opening it asks nothing, moves held back or not"
    );
    assert_eq!(
        at(&menu, Row::DeleteBranch),
        greyed(Why::CheckedOutElsewhere)
    );
    assert_eq!(at(&menu, Row::DeleteBoth), greyed(Why::CheckedOutElsewhere));
    assert_eq!(
        at(&menu, Row::DeleteRemoteBranch),
        LIVE,
        "the reading goes all the same"
    );
    assert_eq!(
        at(&menu, Row::Pull),
        greyed(Why::CheckedOutElsewhere),
        "said before the operation: nothing done here lifts it"
    );
    assert_eq!(
        at(&menu, Row::WorktreeAdd),
        greyed(Why::CheckedOutElsewhere)
    );
}

/// The `!` follows the move held back — unmerged files with no operation
/// too —, not the operation's badge.
#[test]
fn a_move_held_back_asks_first() {
    let blocked = TreeStanding {
        moves_blocked: true,
        ..on_main()
    };
    assert!(row(BRANCH, "feat", &blocked).switch_asks());
    let badge = TreeStanding {
        op_text: "MERGING".into(),
        ..on_main()
    };
    assert!(!row(BRANCH, "feat", &badge).switch_asks());
}

#[test]
fn a_remote_rows_delete_ignores_who_holds_its_local_branch() {
    let tree = on_main();
    let menu = said(&Subject {
        leads: Leads::Holder,
        ..row(REMOTE, "origin/feat", &tree)
    });
    assert_eq!(at(&menu, Row::DeleteRemoteBranch), LIVE);
}

#[test]
fn a_drifted_reading_keeps_the_local_delete_and_greys_the_far_ones() {
    let tree = on_main();
    let menu = said(&Subject {
        far: tracking(Tracks::Drifted, 0),
        ..row(BRANCH, "feat", &tree)
    });
    assert_eq!(at(&menu, Row::DeleteBranch), LIVE);
    assert_eq!(
        at(&menu, Row::DeleteRemoteBranch),
        greyed(Why::ReadingDrifted)
    );
    assert_eq!(at(&menu, Row::DeleteBoth), greyed(Why::ReadingDrifted));
}

#[test]
fn a_stopped_operation_greys_what_starts_history_and_no_delete() {
    let tree = stopped(on_main());
    let feat = Subject {
        far: tracking(Tracks::Together, 0),
        ..row(BRANCH, "feat", &tree)
    };
    let menu = said(&feat);
    for row in [
        Row::BranchHere,
        Row::Merge,
        Row::Rebase,
        Row::Pull,
        Row::TagHere,
    ] {
        assert_eq!(at(&menu, row), greyed(Why::StoppedOperation), "{row:?}");
    }
    assert!(feat.switch_asks(), "the move asks first");
    assert_eq!(
        at(&menu, Row::Reach),
        LIVE,
        "and presses through to its question"
    );
    assert_eq!(at(&menu, Row::DeleteBranch), LIVE);
    assert_eq!(
        at(&menu, Row::WorktreeHere),
        LIVE,
        "nothing in this worktree is touched"
    );
}

/// Detached, or before HEAD is read, no branch moves: nothing is brought
/// in, the tab's comparison has no end, and every branch is aside.
#[test]
fn detached_there_is_no_branch_to_bring_anything_into() {
    for tree in [TreeStanding::detached(), TreeStanding::default()] {
        let menu = said(&Subject {
            far: tracking(Tracks::Together, 0),
            ..row(BRANCH, "main", &tree)
        });
        assert_eq!(at(&menu, Row::Merge), None);
        assert_eq!(at(&menu, Row::Rebase), None);
        assert_eq!(at(&menu, Row::Reach), LIVE, "the way back onto a branch");
        assert_eq!(at(&menu, Row::Pull), LIVE, "pulled aside");
        assert_eq!(at(&menu, Row::WorktreeAdd), LIVE, "no branch is out here");
        let remote = said(&row(REMOTE, "origin/main", &tree));
        assert_eq!(at(&remote, Row::Pull), None);
    }
}

#[test]
fn a_tag_moves_nowhere_but_starts_branches_sends_and_deletes() {
    let tree = on_main();
    let menu = said(&Subject {
        far: tag_far(TagSides::Here, "origin", TagDeleteHeld::No),
        ..row(TAG, "v1", &tree)
    });
    assert_eq!(at(&menu, Row::Reach), None);
    for row in [Row::BranchHere, Row::TagHere, Row::PushTag, Row::DeleteTag] {
        assert_eq!(at(&menu, row), LIVE, "{row:?}");
    }
}

#[test]
fn each_tag_row_needs_the_side_it_names() {
    let tree = on_main();
    let rows = |sides: TagSides| {
        let menu = said(&Subject {
            far: tag_far(sides, "origin", TagDeleteHeld::No),
            ..row(TAG, "v1", &tree)
        });
        [
            Row::PushTag,
            Row::DeleteTag,
            Row::DeleteRemoteTag,
            Row::DeleteTagBoth,
        ]
        .map(|row| at(&menu, row))
    };
    assert_eq!(rows(TagSides::Here), [LIVE, LIVE, None, None]);
    assert_eq!(
        rows(TagSides::Remote),
        [None, None, LIVE, None],
        "a tag only a remote has is not sent"
    );
    assert_eq!(rows(TagSides::Both), [LIVE, LIVE, LIVE, LIVE]);
    let unread = said(&row(TAG, "v1", &tree));
    assert_eq!(
        at(&unread, Row::DeleteTag),
        LIVE,
        "unread reads as a tag here"
    );
    assert_eq!(at(&unread, Row::DeleteRemoteTag), None);
}

#[test]
fn without_a_remote_a_tag_greys_what_reaches_over_there() {
    let tree = on_main();
    let menu = said(&Subject {
        far: tag_far(TagSides::Both, "", TagDeleteHeld::No),
        ..row(TAG, "v1", &tree)
    });
    for row in [Row::PushTag, Row::DeleteRemoteTag, Row::DeleteTagBoth] {
        assert_eq!(at(&menu, row), greyed(Why::NoRemote), "{row:?}");
    }
    assert_eq!(
        at(&menu, Row::DeleteTag),
        LIVE,
        "the name here goes all the same"
    );
    let unread = said(&row(TAG, "v1", &tree));
    assert_eq!(at(&unread, Row::PushTag), greyed(Why::NoRemote));
}

/// Held back over there, both rows that reach it grey and say why; the push
/// is not gated on drift — over a name elsewhere it is the leased overwrite.
#[test]
fn a_tag_held_back_over_there_greys_both_rows_that_reach_it() {
    let tree = on_main();
    for (held_back, why) in [
        (TagDeleteHeld::Drifted, Why::TagDrifted),
        (TagDeleteHeld::Unnamed, Why::TagUnnamed),
    ] {
        let menu = said(&Subject {
            far: tag_far(TagSides::Both, "origin", held_back),
            ..row(TAG, "v1", &tree)
        });
        assert_eq!(at(&menu, Row::DeleteRemoteTag), greyed(why));
        assert_eq!(at(&menu, Row::DeleteTagBoth), greyed(why));
        assert_eq!(at(&menu, Row::DeleteTag), LIVE);
        assert_eq!(at(&menu, Row::PushTag), LIVE);
    }
}

#[test]
fn a_stopped_operation_holds_no_tag_back() {
    let tree = stopped(on_main());
    let menu = said(&Subject {
        far: tag_far(TagSides::Both, "origin", TagDeleteHeld::No),
        ..row(TAG, "v1", &tree)
    });
    for row in [
        Row::PushTag,
        Row::DeleteTag,
        Row::DeleteRemoteTag,
        Row::DeleteTagBoth,
    ] {
        assert_eq!(at(&menu, row), LIVE, "{row:?}");
    }
}

/// What brings a stash back is on its row too: the details pane's band
/// shows the row chosen, not always the one right-clicked (デザイン規約
/// §メニュー).
#[test]
fn a_stash_is_applied_popped_dropped_or_hidden() {
    let tree = on_main();
    let menu = said(&row(STASH, "stash@{0}", &tree));
    assert_eq!(
        menu.keys().copied().collect::<Vec<_>>(),
        [
            Row::ApplyStash,
            Row::PopStash,
            Row::DropStash,
            Row::HideStash
        ]
    );
}

/// The left pane's rows all name something: one that names nothing has no
/// menu.
#[test]
fn a_listed_row_naming_nothing_has_no_menu() {
    let tree = on_main();
    let named = row(None, "", &tree);
    assert_eq!(
        lines(
            named.open,
            &On::Ref(Facts::of_subject(&named)),
            &Footprint::none()
        ),
        None
    );
}

#[test]
fn a_tab_not_open_greys_every_row_under_one_reason() {
    let tree = on_main();
    let closed = Subject {
        open: false,
        far: tracking(Tracks::Together, 0),
        ..row(BRANCH, "feat", &tree)
    };
    let menu = said(&closed);
    assert_eq!(menu.len(), 15);
    assert!(
        menu.values().all(|&can| can == Can::No(Why::Opening)),
        "{menu:?}"
    );
    assert_eq!(closed.worktree_checkout(), None);
}

/// Another worktree leads to itself and asks nothing; the one the tab shows
/// leads nowhere and is not removed from under it; the lock is said first;
/// the repository's own is never removed.
#[test]
fn a_worktrees_row_leads_to_it_and_removes_it() {
    let blocked = TreeStanding {
        moves_blocked: true,
        ..on_main()
    };
    let other = |here: bool, locked: bool| Subject {
        worktree: Some(RowWorktree {
            main: false,
            here,
            locked,
            changed: false,
        }),
        leads: if here { Leads::Nowhere } else { Leads::Itself },
        ..row(WORKTREE, "/w/side", &blocked)
    };
    let elsewhere = other(false, false);
    let menu = said(&elsewhere);
    assert_eq!(at(&menu, Row::Reach), LIVE);
    assert!(!elsewhere.switch_asks());
    assert_eq!(at(&menu, Row::RemoveWorktree), LIVE);
    for row in [Row::BranchHere, Row::WorktreeHere, Row::TagHere] {
        assert_eq!(at(&menu, row), LIVE, "{row:?}: as its commit's");
    }
    // The gate stands with no operation: unmerged paths, which git merges
    // and rebases nothing over.
    for row in [Row::Merge, Row::Rebase] {
        assert_eq!(at(&menu, row), greyed(Why::ConflictsHere), "{row:?}");
    }
    assert_eq!(at(&menu, Row::DeleteBranch), None);
    let shown = said(&other(true, false));
    assert_eq!(at(&shown, Row::Reach), None);
    assert_eq!(at(&shown, Row::RemoveWorktree), greyed(Why::ShownHere));
    // Hidden as from the eye on its row, which the graph draws past while the
    // tab stands there.
    assert_eq!(at(&shown, Row::HideWorktree), LIVE);
    assert_eq!(
        at(&said(&other(true, true)), Row::RemoveWorktree),
        greyed(Why::Locked)
    );
    let own = said(&Subject {
        worktree: Some(RowWorktree {
            main: true,
            here: false,
            locked: false,
            changed: false,
        }),
        leads: Leads::Itself,
        ..row(WORKTREE, "/w/repo", &blocked)
    });
    assert_eq!(at(&own, Row::RemoveWorktree), None);
    assert_eq!(at(&own, Row::HideWorktree), LIVE);
}

/// What acts on a worktree itself, whatever branch it has out: its removal,
/// and whether the graph draws it — what a worktree's row still offers once
/// the worktree has another branch out than its menu was raised on
/// (`RefRowMenu.standOn`).
#[test]
fn a_worktrees_own_rows_act_on_the_worktree_itself() {
    let on_worktree: Vec<Row> = Row::ALL
        .iter()
        .copied()
        .filter(|row| row.on_worktree())
        .collect();
    assert_eq!(on_worktree, [Row::RemoveWorktree, Row::HideWorktree]);
}

/// The worktree a menu was raised on has left its branch where it has gone,
/// is on no branch, or on a branch of another name — a switch, or a rename
/// read on one listing before the other, in either order: the menu cannot
/// tell the two apart until both land, and holds the branch's rows grey.
#[test]
fn a_worktree_leaves_its_branch_for_any_other_name() {
    let on = WorktreeOut::Branch;
    assert!(!worktree_left("topic", on("topic")), "still out");
    assert!(worktree_left("topic", WorktreeOut::Gone), "removed outside");
    assert!(worktree_left("topic", WorktreeOut::Detached));
    assert!(worktree_left("topic", on("zz-other")), "switched");
    // `topic` renamed `topic-b` outside: the worktrees read first…
    assert!(worktree_left("topic", on("topic-b")));
    // …or the branches, the menu following the name on them…
    assert!(worktree_left("topic-b", on("topic")));
    // …and both read: the menu's branch is out again.
    assert!(!worktree_left("topic-b", on("topic-b")), "both read");
}

/// git keeps a branch to one worktree; the reasons come in order, then where
/// the new one would go.
#[test]
fn worktree_add_takes_out_a_branch_no_worktree_has() {
    let tree = on_main();
    // A stopped rebase leaves the tree detached, and git still counts the
    // branch it keeps as out here.
    let rebasing = TreeStanding::detached()
        .standing("REBASE 1/3")
        .keeping("feat", Keeper::Rebase);
    let free = row(BRANCH, "feat", &tree);
    assert_eq!(free.worktree_checkout(), Some(WorktreeCheckout::Branch));
    assert_eq!(at(&said(&free), Row::WorktreeAdd), LIVE);
    let cases = [
        (row(BRANCH, "main", &tree), Why::OnThisBranch),
        (
            Subject {
                leads: Leads::Holder,
                ..row(BRANCH, "feat", &tree)
            },
            Why::CheckedOutElsewhere,
        ),
        (row(BRANCH, "feat", &rebasing), Why::KeptBy(Keeper::Rebase)),
        (
            Subject {
                placing: Placing::Beside { taken: true },
                ..row(BRANCH, "feat", &tree)
            },
            Why::PlaceTaken,
        ),
    ];
    for (row, why) in cases {
        assert_eq!(at(&said(&row), Row::WorktreeAdd), greyed(why), "{why:?}");
    }
    let taken = said(&Subject {
        placing: Placing::Beside { taken: true },
        ..row(BRANCH, "feat", &tree)
    });
    assert_eq!(
        at(&taken, Row::WorktreeHere),
        LIVE,
        "the box names a folder of its own"
    );
    // Nowhere, each reason its own; before the worktree listing lands, no
    // place is known either way.
    for (placing, why) in [
        (Placing::Nowhere(Nowhere::Bare), Why::Nowhere(Nowhere::Bare)),
        (Placing::Nowhere(Nowhere::Root), Why::Nowhere(Nowhere::Root)),
        (Placing::Unread, Why::WorktreesUnread),
    ] {
        let menu = said(&Subject {
            placing,
            ..row(BRANCH, "feat", &tree)
        });
        for row in [Row::WorktreeHere, Row::WorktreeAdd] {
            assert_eq!(at(&menu, row), greyed(why), "{row:?} {placing:?}");
        }
    }
}

/// Every place goes out in a word of its own and reads back as itself.
#[test]
fn every_placing_word_reads_back_as_what_wrote_it() {
    for placing in [
        Placing::Unread,
        Placing::Nowhere(Nowhere::Bare),
        Placing::Nowhere(Nowhere::Root),
        Placing::Beside { taken: false },
        Placing::Beside { taken: true },
    ] {
        assert_eq!(Placing::from_word(placing.word()), Some(placing));
    }
    assert_eq!(Placing::from_word(""), None);
    for history in [History::Straight, History::PastMerge, History::Off] {
        assert_eq!(History::from_word(history.word()), Some(history));
    }
    assert_eq!(History::from_word(""), None, "the window cannot say");
}

/// Any row with a commit but a stash makes a new branch out in a new
/// worktree, the current branch's too.
#[test]
fn any_commit_takes_a_new_branch_out_in_a_new_worktree() {
    let tree = on_main();
    for subject in [
        row(BRANCH, "main", &tree),
        row(REMOTE, "origin/feat", &tree),
        row(TAG, "v1", &tree),
        on_graph(row(None, "", &tree)),
    ] {
        let menu = said(&subject);
        assert_eq!(at(&menu, Row::WorktreeHere), LIVE, "{:?}", subject.kind);
    }
    let stash = said(&row(STASH, "stash@{0}", &tree));
    assert_eq!(at(&stash, Row::WorktreeHere), None);
}

/// A commit's row, a tag's and a worktree's on no branch have no branch of
/// their own to take out: `Create worktree here…` alone.
#[test]
fn a_row_with_no_branch_of_its_own_takes_none_out() {
    let tree = on_main();
    let detached_worktree = Subject {
        worktree: Some(RowWorktree {
            main: false,
            here: false,
            locked: false,
            changed: false,
        }),
        leads: Leads::Itself,
        ..row(WORKTREE, "/w/detached", &tree)
    };
    for subject in [
        on_graph(row(None, "", &tree)),
        row(TAG, "v1", &tree),
        detached_worktree,
    ] {
        let kind = subject.kind;
        assert_eq!(subject.worktree_checkout(), None, "{kind:?}");
        let menu = said(&subject);
        assert_eq!(at(&menu, Row::WorktreeAdd), None, "{kind:?}");
        assert_eq!(at(&menu, Row::WorktreeHere), LIVE, "{kind:?}");
    }
}

#[test]
fn a_remote_branch_makes_its_local_one_only_where_there_is_none() {
    let tree = on_main();
    let remote = row(REMOTE, "origin/feat", &tree);
    assert_eq!(remote.worktree_checkout(), Some(WorktreeCheckout::Track));
    assert_eq!(at(&said(&remote), Row::WorktreeAdd), LIVE);
    for there in [
        Subject {
            local_listed: true,
            ..row(REMOTE, "origin/feat", &tree)
        },
        Subject {
            leads: Leads::Holder,
            ..row(REMOTE, "origin/feat", &tree)
        },
    ] {
        assert_eq!(there.worktree_checkout(), None, "its own row takes it out");
        assert_eq!(
            at(&said(&there), Row::WorktreeAdd),
            greyed(Why::LocalBranchThere)
        );
    }
}

/// A reading no one remote owns (`gone/main`, its remote out of the
/// configuration) keeps a remote branch's rows and greys the one git
/// refuses on it, for that reason: the delete over there. The move and
/// `worktree add` stand — they make the branch at the commit the row shows,
/// and git's refusal to track the reading after lands as a notice —, and so
/// does what reads the reading alone. A branch with no upstream reaches
/// no reading, and whose one is greys none of its rows.
#[test]
fn a_reading_no_remote_owns_greys_only_the_delete_over_there() {
    let tree = on_main();
    let owned = said(&row(REMOTE, "origin/feat", &tree));
    let gone = Subject {
        owning: Owning::Nobody,
        ..row(REMOTE, "gone/main", &tree)
    };
    let menu = said(&gone);
    assert_eq!(
        menu.keys().collect::<Vec<_>>(),
        owned.keys().collect::<Vec<_>>(),
        "the same rows: whose it is only greys them"
    );
    assert_eq!(at(&menu, Row::DeleteRemoteBranch), greyed(Why::Unowned));
    for stands in [
        Row::Reach,
        Row::WorktreeAdd,
        Row::BranchHere,
        Row::Merge,
        Row::Rebase,
        Row::WorktreeHere,
    ] {
        assert_eq!(at(&menu, stands), LIVE, "{stands:?}");
    }
    assert_eq!(gone.worktree_checkout(), Some(WorktreeCheckout::Track));
    let branch = Subject {
        owning: Owning::Nobody,
        ..row(BRANCH, "feat", &tree)
    };
    assert_eq!(said(&branch), said(&row(BRANCH, "feat", &tree)));
}

/// A reading two remotes fetch into greys the same one, saying so: no one
/// remote is the one the delete would go to, and "no remote fetches it"
/// would be untrue there. The move and `worktree add` stand, as on a
/// reading no one owns.
#[test]
fn a_reading_two_remotes_fetch_into_greys_the_delete_for_its_own_reason() {
    let tree = on_main();
    let shared = Subject {
        owning: Owning::Shared,
        ..row(REMOTE, "origin/feat", &tree)
    };
    let menu = said(&shared);
    assert_eq!(at(&menu, Row::DeleteRemoteBranch), greyed(Why::Shared));
    for stands in [
        Row::Reach,
        Row::WorktreeAdd,
        Row::BranchHere,
        Row::Merge,
        Row::Rebase,
        Row::WorktreeHere,
    ] {
        assert_eq!(at(&menu, stands), LIVE, "{stands:?}");
    }
    assert_eq!(shared.worktree_checkout(), Some(WorktreeCheckout::Track));
}

/// A reading its one remote fetches from a ref that is no branch
/// (`prs/12`, off `refs/pull/12/head`) is that remote's: git tracks it, so
/// the move and `worktree add` stand; only the delete over there greys,
/// there being no branch there to delete.
#[test]
fn a_reading_fetched_from_no_branch_greys_only_the_delete_over_there() {
    let tree = on_main();
    let owned = said(&row(REMOTE, "origin/feat", &tree));
    let pull = Subject {
        owning: Owning::Ref,
        ..row(REMOTE, "prs/12", &tree)
    };
    let menu = said(&pull);
    assert_eq!(
        menu.keys().collect::<Vec<_>>(),
        owned.keys().collect::<Vec<_>>()
    );
    assert_eq!(at(&menu, Row::DeleteRemoteBranch), greyed(Why::Branchless));
    for stands in [Row::Reach, Row::WorktreeAdd, Row::BranchHere, Row::Merge] {
        assert_eq!(at(&menu, stands), LIVE, "{stands:?}");
    }
    assert_eq!(pull.worktree_checkout(), Some(WorktreeCheckout::Track));
}

/// A local branch reaches over there through its upstream, so whose that
/// reading is greys its row's deletes over there for the remote row's
/// reasons: `12`, made off `prs/12`, tracks `origin`'s `refs/pull/12/head`,
/// and no branch over there is there for the delete over there or the
/// delete of both to take. The local delete stands.
#[test]
fn a_branch_whose_upstream_is_no_ones_branch_greys_its_deletes_over_there() {
    let tree = on_main();
    for (owning, why) in [
        (Owning::Nobody, Why::Unowned),
        (Owning::Shared, Why::Shared),
        (Owning::Ref, Why::Branchless),
    ] {
        let menu = said(&Subject {
            far: tracking(Tracks::Together, 0),
            owning,
            ..row(BRANCH, "12", &tree)
        });
        assert_eq!(
            at(&menu, Row::DeleteRemoteBranch),
            greyed(why),
            "{owning:?}"
        );
        assert_eq!(at(&menu, Row::DeleteBoth), greyed(why), "{owning:?}");
        assert_eq!(at(&menu, Row::DeleteBranch), LIVE, "{owning:?}");
    }
}

/// HEAD on a branch with no commits yet has nothing to undo, rebase or
/// rewrite: `rebase` greys on the left pane's rows of another branch, a
/// remote branch and a tag, and a graph row's revert, rebase and rewrites
/// grey alike, while what takes the branch to a commit — cherry-pick,
/// merge, reset — stays live (`integrate_integration`'s periodic tests
/// hold merge's and rebase's answers; revert's, cherry-pick's and reset's
/// were measured on 2.55 — `TreeStanding::head_unborn`).
#[test]
fn an_unborn_head_greys_what_needs_its_history() {
    let unborn = TreeStanding {
        head_oid: String::new(),
        ..TreeStanding::on("fresh")
    };
    for kind in [BRANCH, REMOTE, TAG] {
        let listed = said(&Subject {
            commit: Some(oid(OTHER)),
            ..row(kind, "feat", &unborn)
        });
        assert_eq!(
            at(&listed, Row::Rebase),
            greyed(Why::HeadUnborn),
            "{kind:?}"
        );
        assert_eq!(at(&listed, Row::Merge), LIVE, "{kind:?}");
    }
    let graph = said(&on_graph(Subject {
        commit: Some(oid(OTHER)),
        ..row(None, "", &unborn)
    }));
    for row in [
        Row::Revert,
        Row::Squash,
        Row::Drop,
        Row::RebaseInteractive,
        Row::Rebase,
    ] {
        assert_eq!(at(&graph, row), greyed(Why::HeadUnborn), "{row:?}");
    }
    for row in [
        Row::CherryPick,
        Row::Merge,
        Row::ResetSoft,
        Row::ResetMixed,
        Row::ResetHard,
    ] {
        assert_eq!(at(&graph, row), LIVE, "{row:?}");
    }
}

/// A graph row's commit off the history of the branch HEAD is on has
/// nothing a rewrite can take: squash, drop and `rebase --interactive`
/// grey, while revert and cherry-pick — which act on top of HEAD — stay
/// live. Past a merge they grey too: core turns the range down before
/// anything runs. Where the commits read for the graph cannot say, the rows
/// stay live and git answers.
#[test]
fn a_rewrite_greys_on_a_commit_off_heads_history() {
    let tree = on_main();
    let graph = |history| {
        said(&on_graph(Subject {
            history,
            ..row(None, "", &tree)
        }))
    };
    let rewrites = [Row::Squash, Row::Drop, Row::RebaseInteractive];
    let off = graph(Some(History::Off));
    for row in rewrites {
        assert_eq!(at(&off, row), greyed(Why::OffBranch), "{row:?}");
    }
    assert_eq!(at(&off, Row::Revert), LIVE);
    assert_eq!(at(&off, Row::CherryPick), LIVE);
    let past = graph(Some(History::PastMerge));
    for row in rewrites {
        assert_eq!(at(&past, row), greyed(Why::PastMerge), "{row:?}");
    }
    assert_eq!(at(&past, Row::Revert), LIVE);
    for history in [Some(History::Straight), None] {
        let menu = graph(history);
        for row in rewrites {
            assert_eq!(at(&menu, row), LIVE, "{row:?} {history:?}");
        }
    }
}

#[test]
fn a_merge_commit_greys_its_pick_and_its_revert() {
    let tree = on_main();
    let graph = |parents| {
        said(&on_graph(Subject {
            parents,
            ..row(None, "", &tree)
        }))
    };
    let merge = graph(Some(2));
    assert_eq!(at(&merge, Row::CherryPick), greyed(Why::MergeCommit));
    assert_eq!(at(&merge, Row::Revert), greyed(Why::MergeCommit));
    for parents in [Some(1), Some(0), None] {
        let menu = graph(parents);
        assert_eq!(at(&menu, Row::CherryPick), LIVE, "{parents:?}");
        assert_eq!(at(&menu, Row::Revert), LIVE, "{parents:?}");
    }
}

#[test]
fn a_first_commit_greys_its_squash_and_the_branch_s_only_one_its_drop() {
    let tree = on_main();
    let graph = |commit, parents| {
        said(&on_graph(Subject {
            commit: Some(oid(commit)),
            history: Some(History::Straight),
            parents,
            ..row(None, "", &tree)
        }))
    };
    let first = graph(OTHER, Some(0));
    assert_eq!(at(&first, Row::Squash), greyed(Why::FirstCommit));
    // Under other commits, a drop lays them again on nothing: git takes it.
    assert_eq!(at(&first, Row::Drop), LIVE);
    let only = graph(HEAD, Some(0));
    assert_eq!(at(&only, Row::Drop), greyed(Why::OnlyCommit));
    assert_eq!(at(&only, Row::RebaseInteractive), LIVE);
    for parents in [Some(1), None] {
        let menu = graph(HEAD, parents);
        assert_eq!(at(&menu, Row::Squash), LIVE, "{parents:?}");
        assert_eq!(at(&menu, Row::Drop), LIVE, "{parents:?}");
    }
}

/// A squash takes the commit it folds into into its range: where that
/// commit is a merge, core turns the range down as one past a merge
/// (`report::rewrite_across_merge`), and the row says it folds into a merge —
/// no merge stands above it. A drop and the plan start at the row, under
/// which the merge stays; where the window cannot say, git answers.
#[test]
fn a_squash_into_a_merge_greys_saying_so() {
    let tree = on_main();
    let graph = |parent_parents| {
        said(&on_graph(Subject {
            history: Some(History::Straight),
            parents: Some(1),
            parent_parents,
            ..row(None, "", &tree)
        }))
    };
    let onto = graph(Some(2));
    assert_eq!(at(&onto, Row::Squash), greyed(Why::IntoMerge));
    assert_eq!(at(&onto, Row::Drop), LIVE);
    assert_eq!(at(&onto, Row::RebaseInteractive), LIVE);
    for parent_parents in [Some(1), Some(0), None] {
        assert_eq!(
            at(&graph(parent_parents), Row::Squash),
            LIVE,
            "{parent_parents:?}"
        );
    }
}

/// Where a shallow clone's history stops, a rewrite whose range reaches
/// under it greys (`report::rewrite_unfetched_base`, the plan's
/// `unfetched-base`): a drop and the plan of the edge itself — the branch's
/// only commit here too —, a squash of the commit on it. A drop on the edge
/// and a squash of the edge reach no further than they do anywhere.
#[test]
fn a_rewrite_reaching_under_a_shallow_edge_greys() {
    let tree = on_main();
    let graph = |commit, parents, shallow| {
        said(&on_graph(Subject {
            commit: Some(oid(commit)),
            history: Some(History::Straight),
            parents: Some(parents),
            shallow,
            ..row(None, "", &tree)
        }))
    };
    let edge = graph(OTHER, 0, crate::menu::Shallow::Edge);
    assert_eq!(at(&edge, Row::Drop), greyed(Why::UnfetchedBase));
    assert_eq!(
        at(&edge, Row::RebaseInteractive),
        greyed(Why::UnfetchedBase)
    );
    assert_eq!(at(&edge, Row::Squash), greyed(Why::FirstCommit));
    let only = graph(HEAD, 0, crate::menu::Shallow::Edge);
    assert_eq!(at(&only, Row::Drop), greyed(Why::UnfetchedBase));
    let on_edge = graph(OTHER, 1, crate::menu::Shallow::OnEdge);
    assert_eq!(at(&on_edge, Row::Squash), greyed(Why::UnfetchedBase));
    assert_eq!(at(&on_edge, Row::Drop), LIVE);
    assert_eq!(at(&on_edge, Row::RebaseInteractive), LIVE);
}

#[test]
fn with_no_identity_the_rows_that_make_a_commit_grey_and_a_fast_forward_does_not() {
    let tree = on_main();
    let graph = |commit, history, fast_forward| {
        said(&on_graph(Subject {
            commit: Some(oid(commit)),
            history,
            fast_forward,
            parents: Some(1),
            identity: Recordable::default(),
            ..row(None, "", &tree)
        }))
    };
    let ahead = graph(OTHER, Some(History::Off), Some(true));
    assert_eq!(at(&ahead, Row::Merge), LIVE);
    assert_eq!(at(&ahead, Row::Rebase), LIVE);
    assert_eq!(at(&ahead, Row::CherryPick), greyed(Why::NoIdentity));
    assert_eq!(at(&ahead, Row::Revert), greyed(Why::NoIdentity));
    let apart = graph(OTHER, Some(History::Off), Some(false));
    assert_eq!(at(&apart, Row::Merge), greyed(Why::NoIdentity));
    assert_eq!(at(&apart, Row::Rebase), greyed(Why::NoIdentity));
    // Where the window cannot say, git answers at the press.
    let unread = graph(OTHER, None, None);
    assert_eq!(at(&unread, Row::Merge), LIVE);
    assert_eq!(at(&unread, Row::Rebase), LIVE);
    let below = graph(OTHER, Some(History::PastMerge), Some(false));
    assert_eq!(at(&below, Row::Squash), greyed(Why::PastMerge));
    let mine = graph(OTHER, Some(History::Straight), Some(false));
    assert_eq!(at(&mine, Row::Squash), greyed(Why::NoIdentity));
    assert_eq!(at(&mine, Row::Drop), greyed(Why::NoIdentity));
    // The plan's run says what it takes; opening it takes nothing.
    assert_eq!(at(&mine, Row::RebaseInteractive), LIVE);
    // A drop of the tip lays nothing again.
    let tip = graph(HEAD, Some(History::Straight), None);
    assert_eq!(at(&tip, Row::Drop), LIVE);
}

/// git keeps a worktree that holds uncommitted work: its remove greys,
/// after the lock and the tab standing in it.
#[test]
fn a_worktree_holding_uncommitted_work_greys_its_remove() {
    let tree = on_main();
    let side = |locked: bool, changed: bool| {
        said(&Subject {
            worktree: Some(RowWorktree {
                main: false,
                here: false,
                locked,
                changed,
            }),
            leads: Leads::Itself,
            ..row(WORKTREE, "/w/side", &tree)
        })
    };
    assert_eq!(
        at(&side(false, true), Row::RemoveWorktree),
        greyed(Why::WorktreeChanged)
    );
    assert_eq!(
        at(&side(true, true), Row::RemoveWorktree),
        greyed(Why::Locked)
    );
    assert_eq!(at(&side(false, false), Row::RemoveWorktree), LIVE);
}

/// A rewrite of the merge itself takes the merge into its range, which
/// core turns down as one past it; the row says the commit is a merge.
#[test]
fn a_rewrite_of_a_merge_commit_greys_as_a_merge_commit() {
    let tree = on_main();
    let menu = said(&on_graph(Subject {
        history: Some(History::Straight),
        parents: Some(2),
        ..row(None, "", &tree)
    }));
    for row in [Row::Squash, Row::Drop, Row::RebaseInteractive] {
        assert_eq!(at(&menu, row), greyed(Why::MergeCommit), "{row:?}");
    }
}

/// `--hard` over a changed file git cannot run Git LFS on fails part-way,
/// the file left deleted; `--soft` and `--mixed` leave the tree be.
#[test]
fn a_changed_file_git_cannot_run_lfs_on_greys_the_hard_reset_alone() {
    let tree = on_main();
    let menu = said(&on_graph(Subject {
        uncommitted: true,
        lfs_stuck: true,
        ..row(None, "", &tree)
    }));
    assert_eq!(at(&menu, Row::ResetHard), greyed(Why::LfsStuck));
    assert_eq!(at(&menu, Row::ResetMixed), LIVE);
    assert_eq!(at(&menu, Row::ResetSoft), LIVE);
}
