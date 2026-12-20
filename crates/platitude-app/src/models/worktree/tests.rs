use super::*;
use platitude_core::opstate::OpState;
use platitude_core::status::{StatusItem, WorktreeStatus};
use platitude_core::worktrees::{Keeper, KeptBranch};

const ROOT: &str = "1111111111111111111111111111111111111111";
const NEXT: &str = "2222222222222222222222222222222222222222";
/// Commits a stopped operation is told apart by.
const ONE: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const TWO: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const THREE: &str = "cccccccccccccccccccccccccccccccccccccccc";

fn head_on(branch: &str, oid_hex: &str, seq: u64) -> StateMsg {
    StateMsg::Head(HeadMsg {
        oid: crate::encode::oid_arg(oid_hex),
        branch: branch.to_string(),
        detached: false,
        kept: None,
        seq,
    })
}

/// HEAD on no branch at `oid_hex`, with `kept` the branch a rebase keeps
/// to the worktree ("" for none).
fn head_detached(oid_hex: &str, kept: &str, seq: u64) -> StateMsg {
    StateMsg::Head(HeadMsg {
        oid: crate::encode::oid_arg(oid_hex),
        branch: String::new(),
        detached: true,
        kept: (!kept.is_empty()).then(|| KeptBranch {
            branch: kept.to_string(),
            by: Keeper::Rebase,
        }),
        seq,
    })
}

fn head(oid_hex: &str, seq: u64) -> StateMsg {
    head_on("main", oid_hex, seq)
}

fn status(items: Vec<StatusItem>) -> StateMsg {
    status_of("main", None, 0, 1, items)
}

fn status_of(
    branch: &str,
    upstream: Option<&str>,
    ahead: u32,
    head_seq: u64,
    items: Vec<StatusItem>,
) -> StateMsg {
    StateMsg::Status(Box::new(StatusMsg {
        status: Arc::new(WorktreeStatus {
            branch_oid: None,
            branch_head: Some(branch.to_string()),
            upstream: upstream.map(str::to_string),
            upstream_counts: upstream.map(|_| platitude_core::AheadBehind { ahead, behind: 0 }),
            items,
            gitlinks: Vec::new(),
            staged_print: 0,
        }),
        head_seq,
        looked: 0,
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
    }))
}

/// HEAD comes off its own report and nothing else: a status that
/// names no commit does not make the tree unborn once a HEAD is known.
#[test]
fn head_is_the_reports_own_and_the_status_does_not_overwrite_it() {
    let mut model = WorktreeModel::default();
    assert!(!model.absorb(Vec::new()), "nothing arrived, nothing said");
    assert!(!model.head_known);
    assert!(model.absorb(vec![head(ROOT, 1), status(Vec::new())]));
    assert!(model.head_known);
    assert!(model.loaded);
    assert_eq!(model.head_oid, ROOT);
    assert_eq!(
        model.branch_oid, ROOT,
        "on a branch, its tip is HEAD's commit"
    );
    assert_eq!(model.head_seq, 1);
    assert!(!model.unborn);
    assert_eq!(model.stash_standing, "clean");
}

/// A status carrying paths a discard cannot copy — every one of them a
/// path git fails a press on.
fn with_not_copied(msg: StateMsg, paths: &[&str]) -> StateMsg {
    with_lfs(msg, paths, paths)
}

/// A status carrying the paths a discard cannot copy, and every path git
/// fails a press on for want of Git LFS.
fn with_lfs(msg: StateMsg, not_copied: &[&str], stuck: &[&str]) -> StateMsg {
    let StateMsg::Status(mut status) = msg else {
        panic!("a status message");
    };
    let owned = |paths: &[&str]| Arc::new(paths.iter().map(|p| (*p).to_string()).collect());
    status.not_copied = owned(not_copied);
    status.lfs_stuck = owned(stuck);
    StateMsg::Status(status)
}

/// The paths are held for the discards to ask of, and `reset --hard`
/// counts only the ones it takes: an untracked file survives it.
#[test]
fn a_reset_hard_loses_an_uncopied_file_only_where_it_takes_it() {
    let changed = StatusItem::Tracked {
        staged: '.',
        unstaged: 'M',
        path: "kept.psd".to_string(),
        orig_path: None,
    };
    let new = StatusItem::Untracked {
        path: "new.psd".to_string(),
    };
    let mut model = WorktreeModel::default();
    model.absorb(vec![
        head(ROOT, 1),
        with_not_copied(status(vec![changed.clone(), new.clone()]), &["new.psd"]),
    ]);
    assert_eq!(model.not_copied, ["new.psd"]);
    assert!(!model.hard_reset_not_copied, "the untracked file survives");

    model.absorb(vec![with_not_copied(
        status(vec![changed, new]),
        &["kept.psd", "new.psd"],
    )]);
    assert!(
        model.hard_reset_not_copied,
        "the changed file goes uncopied"
    );

    model.absorb(vec![status(Vec::new())]);
    assert!(model.not_copied.is_empty());
    assert!(!model.hard_reset_not_copied);
}

fn tracked(staged: char, unstaged: char, path: &str) -> StatusItem {
    StatusItem::Tracked {
        staged,
        unstaged,
        path: path.to_string(),
        orig_path: None,
    }
}

/// A file staged as new and changed again leaves the index at its `−`,
/// where git runs no filter on it: that stays live, while the stash, which
/// cleans it, greys — and so does `reset --hard`, whose copy cannot take
/// the change, whatever commit it goes to. One HEAD has and the tree
/// changed past the index greys all three.
#[test]
fn the_lfs_presses_grey_only_where_git_runs_the_filter_on_the_row() {
    let added = tracked('A', 'M', "new.psd");
    let mut model = WorktreeModel::default();
    model.absorb(vec![
        head(ROOT, 1),
        with_not_copied(status(vec![added.clone()]), &["new.psd"]),
    ]);
    assert!(model.hard_reset_not_copied, "the change goes uncopied");
    assert!(model.unstage_stuck.is_empty(), "its unstage only drops it");
    assert_eq!(model.stash_standing, "lfs-stuck", "the stash cleans it");
    assert!(!model.conflicts_stuck);

    model.absorb(vec![with_not_copied(
        status(vec![added, tracked('M', 'M', "kept.psd")]),
        &["new.psd", "kept.psd"],
    )]);
    assert!(model.hard_reset_not_copied);
    assert_eq!(model.unstage_stuck, ["kept.psd"]);

    let conflicted = StatusItem::Unmerged {
        ours: 'U',
        theirs: 'U',
        path: "both.psd".to_string(),
    };
    model.absorb(vec![with_not_copied(
        status(vec![conflicted]),
        &["both.psd"],
    )]);
    assert!(model.conflicts_stuck, "marking it resolved cleans it");
    assert!(model.unstage_stuck.is_empty());
}

/// A file past the clean filter — staged, deleted, renamed — has nothing
/// left to stage, yet HEAD's content goes back over it: the stash and its
/// row's discard grey on it, the `+` stays (measured on 2.55,
/// `lfs::runs_on`). A staged rename goes back by its old name, and its own
/// stash takes the new name alone. `reset --hard` stays: its copy takes
/// all of it, and whether the commit it goes to puts content back is asked
/// as it runs (`RepoSession::hold_reset`).
#[test]
fn a_file_past_the_clean_filter_greys_what_puts_its_content_back() {
    let mut model = WorktreeModel::default();
    let staged = tracked('M', '.', "staged.psd");
    let deleted = tracked('.', 'D', "gone.psd");
    model.absorb(vec![
        head(ROOT, 1),
        with_lfs(
            status(vec![staged, deleted]),
            &[],
            &["staged.psd", "gone.psd"],
        ),
    ]);
    assert!(model.not_copied.is_empty(), "nothing to stage: `+` stays");
    assert!(!model.hard_reset_not_copied, "nothing the copy cannot take");
    assert_eq!(model.stash_standing, "lfs-stuck");
    assert_eq!(model.unstage_stuck, ["staged.psd"]);
    assert_eq!(
        model.discard_stuck,
        ["staged:staged.psd", "unstaged:gone.psd"]
    );
    assert_eq!(model.stash_stuck, ["staged.psd", "gone.psd"]);

    let renamed = StatusItem::Tracked {
        staged: 'R',
        unstaged: '.',
        path: "new.psd".to_string(),
        orig_path: Some("old.psd".to_string()),
    };
    model.absorb(vec![with_lfs(
        status(vec![renamed, tracked('A', '.', "added.psd")]),
        &[],
        &["old.psd", "added.psd"],
    )]);
    assert!(!model.hard_reset_not_copied);
    assert_eq!(model.stash_standing, "lfs-stuck");
    assert_eq!(model.discard_stuck, ["staged:new.psd"]);
    assert!(model.unstage_stuck.is_empty());
    assert!(
        model.stash_stuck.is_empty(),
        "a stash of the new name leaves the old one"
    );
}

/// `rebase --continue` passes over a gitlink's change and turns down a
/// file's: the status names the gitlinks — one whose folder is gone too.
#[test]
fn a_gitlink_changed_alone_leaves_the_rebase_nothing_unstaged() {
    let of = |items: Vec<StatusItem>| WorktreeStatus {
        items,
        gitlinks: vec!["sub".to_string()],
        ..WorktreeStatus::default()
    };
    let gitlink = of(vec![tracked('M', '.', "f.txt"), tracked('.', 'M', "sub")]);
    assert!(!super::unstaged_besides_gitlinks(&gitlink));
    let removed = of(vec![tracked('.', 'D', "sub")]);
    assert!(!super::unstaged_besides_gitlinks(&removed));
    let file = of(vec![tracked('.', 'M', "sub"), tracked('.', 'M', "f.txt")]);
    assert!(super::unstaged_besides_gitlinks(&file));
    let deleted = of(vec![tracked('.', 'D', "gone.txt")]);
    assert!(super::unstaged_besides_gitlinks(&deleted));
}

#[test]
fn a_branch_with_no_commits_is_unborn_once_head_has_been_read() {
    let mut model = WorktreeModel::default();
    model.absorb(vec![status(Vec::new())]);
    assert!(!model.unborn, "no HEAD report yet is not an unborn branch");
    model.absorb(vec![head("", 1)]);
    assert!(model.unborn);
    assert_eq!(model.stash_standing, "unborn");
}

#[test]
fn detached_names_no_branch_tip() {
    let mut model = WorktreeModel::default();
    model.absorb(vec![head_detached(ROOT, "", 1)]);
    assert_eq!(model.head_oid, ROOT);
    assert_eq!(model.branch_oid, "");
}

/// The branch the menus name as the current one: HEAD's own, or while HEAD
/// is on none the one a rebase or bisect keeps to the worktree — and none
/// where nothing does, or once the tab stands elsewhere.
#[test]
fn the_moved_branch_is_heads_own_or_the_one_an_operation_keeps() {
    let mut model = WorktreeModel::default();
    model.absorb(vec![head(ROOT, 1)]);
    assert_eq!(model.moved_branch, "main");
    assert_eq!(model.kept, None, "HEAD's own is kept by nothing");
    model.absorb(vec![head_detached(NEXT, "main", 2)]);
    assert_eq!(
        (model.branch.as_str(), model.moved_branch.as_str()),
        ("", "main"),
        "a replay's detached HEAD still holds the branch it rewrites"
    );
    assert_eq!(
        model.kept,
        Some(KeptBranch {
            branch: "main".into(),
            by: Keeper::Rebase
        }),
        "and says the rebase keeps it"
    );
    model.absorb(vec![head_detached(NEXT, "", 3)]);
    assert_eq!(model.moved_branch, "", "`rebase --quit` takes it away");
    assert_eq!(model.kept, None);
    model.absorb(vec![head_on("trunk", ROOT, 4)]);
    assert_eq!(
        model.moved_branch, "trunk",
        "a rename outside is named anew"
    );
    model.forget_the_worktree();
    assert_eq!(model.moved_branch, "");
}

/// What a standing menu follows (`RepoPage.menuReadRevision`): it moves when
/// what the menus read of the tree moves, and a read that moved none of it
/// leaves it — so a poll answering what was there stands nothing again.
#[test]
fn the_reading_revision_moves_only_with_what_the_menus_read() {
    let mut model = WorktreeModel::default();
    model.absorb(vec![head(ROOT, 1)]);
    let first = model.reading_revision;
    model.absorb(vec![head(ROOT, 2)]);
    assert_eq!(model.reading_revision, first, "the same HEAD read again");
    model.absorb(vec![head_on("trunk", ROOT, 3)]);
    assert_ne!(model.reading_revision, first, "the branch renamed outside");
    let renamed = model.reading_revision;
    model.absorb(vec![head_detached(ROOT, "", 4)]);
    assert_ne!(model.reading_revision, renamed, "HEAD taken off its branch");
    let detached = model.reading_revision;
    model.forget_the_worktree();
    model.absorb(vec![head_detached(ROOT, "", 1)]);
    assert_ne!(
        model.reading_revision, detached,
        "a tab standing elsewhere reads its first tree as a move, however it compares"
    );
}

#[test]
fn the_published_answer_follows_the_commit_it_is_about() {
    let mut model = WorktreeModel::default();
    model.absorb(vec![
        head(ROOT, 1),
        StateMsg::HeadPublished {
            oid_hex: ROOT.to_string(),
            published: true,
        },
    ]);
    assert!(model.head_published);
    model.absorb(vec![head(NEXT, 2)]);
    assert!(!model.head_published, "an answer about the last commit");
    model.absorb(vec![StateMsg::HeadPublished {
        oid_hex: NEXT.to_string(),
        published: true,
    }]);
    assert!(model.head_published);
}

/// A `false` answer is an answer: known from the first one, whatever
/// it says, until the tab stands in another worktree.
#[test]
fn the_reach_is_known_once_answered_and_until_the_worktree_is_left() {
    let mut model = WorktreeModel::default();
    assert!(!model.head_reach_known);
    model.absorb(vec![StateMsg::HeadReach {
        reached_elsewhere: false,
    }]);
    assert!(model.head_reach_known);
    assert!(!model.head_reached_elsewhere);
    model.forget_the_worktree();
    assert!(!model.head_reach_known);
}

/// The first read after a write reports an unmoved HEAD, and it still
/// counts: `headSeq` is what a landing arms against.
#[test]
fn a_report_that_moved_nothing_still_counts() {
    let mut model = WorktreeModel::default();
    model.absorb(vec![head(ROOT, 1)]);
    model.absorb(vec![head(ROOT, 2)]);
    assert_eq!(model.head_oid, ROOT);
    assert_eq!(model.head_seq, 2);
}

/// `statusSeq` stays with the status, not the HEAD report in hand
/// (`status_seq`).
#[test]
fn the_counts_stand_beside_the_report_they_were_read_under() {
    let mut model = WorktreeModel::default();
    model.absorb(vec![
        head(ROOT, 1),
        status_of("main", None, 0, 1, Vec::new()),
    ]);
    assert_eq!(model.status_seq, 1);
    model.absorb(vec![head(NEXT, 2)]);
    assert_eq!(model.head_seq, 2);
    assert_eq!(model.status_seq, 1, "the counts are still the old tree's");
    model.absorb(vec![status_of("main", None, 0, 2, Vec::new())]);
    assert_eq!(model.status_seq, 2);
}

#[test]
fn the_counts_are_the_branch_they_were_read_with() {
    let mut model = WorktreeModel::default();
    model.absorb(vec![
        head_on("feature", ROOT, 1),
        status_of("feature", Some("origin/feature"), 2, 1, Vec::new()),
    ]);
    assert!(model.counts_settled);
    assert_eq!(model.upstream, "origin/feature");
    assert_eq!(model.upstream_counts.ahead, 2);

    model.absorb(vec![head_on("main", NEXT, 2)]);
    assert!(!model.counts_settled, "feature's counts are not main's");
    assert_eq!(model.upstream, "");
    assert_eq!(
        model.head_push_now(),
        platitude_core::remote::HeadPush::Moving,
        "nothing of main's push is known yet"
    );
    assert_eq!(model.upstream_counts.ahead, 0);

    model.absorb(vec![status_of(
        "main",
        Some("origin/main"),
        0,
        2,
        Vec::new(),
    )]);
    assert!(model.counts_settled);
    assert_eq!(model.upstream, "origin/main");
    assert_eq!(model.upstream_counts.ahead, 0);
}

/// An upstream git names with nothing counted against it — its ref gone —
/// is none the counts speak for; with counts it is, and they go out. The
/// tree says which to the menus, whose pull of the branch HEAD is on
/// stands on it where the listing has no row for the upstream
/// (`TreeStanding::upstream_counted`).
#[test]
fn an_upstream_with_nothing_counted_against_it_is_not_tracked() {
    let read = |counts: Option<platitude_core::AheadBehind>| {
        let mut model = WorktreeModel::default();
        let mut status = status_of("feature", Some("origin/feature"), 0, 1, Vec::new());
        if let StateMsg::Status(read) = &mut status {
            Arc::make_mut(&mut read.status).upstream_counts = counts;
        }
        model.absorb(vec![head_on("feature", ROOT, 1), status]);
        (
            model
                .head_push_now()
                .read()
                .is_some_and(|read| read.upstream_counts.is_some()),
            model.upstream_counts,
            model.pull_blocked,
            model.tree_standing().upstream_counted,
        )
    };
    assert_eq!(
        read(None),
        (false, platitude_core::AheadBehind::default(), false, false)
    );
    let both = platitude_core::AheadBehind {
        ahead: 1,
        behind: 2,
    };
    assert_eq!(read(Some(both)), (true, both, true, true));
}

/// Commits on both sides of the upstream grey the pull; on one side
/// alone, a push or a pull brings the two together. Each count goes out as
/// read.
#[test]
fn commits_on_both_sides_of_the_upstream_block_the_pull() {
    let read = |ahead: u32, behind: u32| {
        let mut model = WorktreeModel::default();
        let mut status = status_of("feature", Some("origin/feature"), ahead, 1, Vec::new());
        if let StateMsg::Status(read) = &mut status {
            Arc::make_mut(&mut read.status).upstream_counts =
                Some(platitude_core::AheadBehind { ahead, behind });
        }
        model.absorb(vec![head_on("feature", ROOT, 1), status]);
        (
            model.upstream_counts.ahead,
            model.upstream_counts.behind,
            model.pull_blocked,
        )
    };
    assert_eq!(read(2, 1), (2, 1, true));
    assert_eq!(read(2, 0), (2, 0, false));
    assert_eq!(read(0, 3), (0, 3, false));
}

/// The push destination's own counts go blank with the upstream's, and so
/// does the branch's own mark.
#[test]
fn the_push_destinations_counts_are_the_branch_they_were_read_with() {
    let mut model = WorktreeModel::default();
    let mut read = status_of("feature", Some("origin/feature"), 0, 1, Vec::new());
    let track = platitude_core::remote::PushTrack {
        remote: "fork".to_string(),
        tracking: "fork/feature".to_string(),
        counts: platitude_core::AheadBehind {
            ahead: 1,
            behind: 2,
        },
    };
    if let StateMsg::Status(status) = &mut read {
        status.push = Some(platitude_core::remote::StatusPush {
            push_remote: Some("fork".to_string()),
            push_default: Some("origin".to_string()),
            upstream_keys: platitude_core::remote::UpstreamKeys {
                remote: Some(".".to_string()),
                merge: Some("refs/heads/main".to_string()),
            },
            track: Some(track.clone()),
        });
    }
    model.absorb(vec![head_on("feature", ROOT, 1), read]);
    let held = model.head_push_now();
    let told = &held.read().expect("feature as the status read it").status;
    assert_eq!(told.track, Some(track));
    assert!(told.upstream_here());
    assert_eq!(told.push_remote.as_deref(), Some("fork"));

    model.absorb(vec![head_on("main", NEXT, 2)]);
    assert_eq!(
        model.head_push_now(),
        platitude_core::remote::HeadPush::Moving,
        "feature's destination, its mark and the mark read beside it are not main's"
    );
}

#[test]
fn the_stash_standing_is_settled_off_head_and_the_counts_together() {
    let mut model = WorktreeModel::default();
    model.absorb(vec![head("", 1)]);
    model.absorb(vec![status(vec![StatusItem::Untracked {
        path: "f.txt".to_string(),
    }])]);
    assert_eq!(model.stash_standing, "unborn", "no commit to stash on");
    assert_eq!(model.stash_why, "no-commits", "in the menus' reason");
    model.absorb(vec![head(ROOT, 2)]);
    assert_eq!(
        model.stash_standing, "ready",
        "the same tree, once it has a commit"
    );
    assert_eq!(model.stash_why, "", "git takes it");
}

/// The badge's word is the only thing on screen naming the stopped
/// operation (`BandStateGroup` / `BandStateCard`). A `match` over
/// `InProgress`, so a fifth operation stops the build here rather than
/// reaching the badge with no word.
#[test]
fn every_operation_that_can_stand_here_reaches_the_badge_under_its_own_word() {
    use platitude_core::integrate::InProgress;

    for op in [
        InProgress::Rebase,
        InProgress::Merge,
        InProgress::CherryPick,
        InProgress::Revert,
    ] {
        let (state, word) = match op {
            InProgress::Rebase => (
                OpState {
                    rebasing: true,
                    ..OpState::default()
                },
                "REBASING",
            ),
            InProgress::Merge => (
                OpState {
                    merging: true,
                    ..OpState::default()
                },
                "MERGING",
            ),
            InProgress::CherryPick => (
                OpState {
                    cherry_picking: true,
                    ..OpState::default()
                },
                "CHERRY-PICKING",
            ),
            InProgress::Revert => (
                OpState {
                    reverting: true,
                    ..OpState::default()
                },
                "REVERTING",
            ),
        };
        let mut model = WorktreeModel::default();
        model.settle_op(&state, "");
        assert_eq!(model.op_text, word);
        assert!(model.op_also.is_empty(), "{word}: one operation, one word");
        assert_eq!(
            model.op_name_now(),
            op.command(),
            "{word}: named as git spells it"
        );
    }
}

/// The badge is measured from which slot each word lands in
/// (`BandStateMetrics.opW`).
#[test]
fn a_bisect_takes_the_second_word_and_the_first_when_it_is_alone() {
    let mut model = WorktreeModel::default();
    model.settle_op(
        &OpState {
            bisecting: true,
            ..OpState::default()
        },
        "",
    );
    assert_eq!(
        (model.op_text.as_str(), model.op_also.as_str()),
        ("BISECTING", "")
    );
    assert_eq!(model.op_name_now(), "bisect");

    model.settle_op(
        &OpState {
            rebasing: true,
            bisecting: true,
            ..OpState::default()
        },
        "",
    );
    assert_eq!(
        (model.op_text.as_str(), model.op_also.as_str()),
        ("REBASING", "BISECTING")
    );
    // The first word's: the one the rows that wait on it name.
    assert_eq!(model.op_name_now(), "rebase");
}

/// HEAD's reading of a kept branch can land before the status that puts
/// the badge up; the rows grey off either (`menu::line`'s `standing`), and
/// the operation is named off whichever came.
#[test]
fn a_kept_branch_names_its_operation_before_the_badge_does() {
    let mut model = WorktreeModel {
        kept: Some(KeptBranch {
            branch: "main".into(),
            by: Keeper::Rebase,
        }),
        ..WorktreeModel::default()
    };
    assert_eq!(model.op_name_now(), "rebase");
    model.settle_op(
        &OpState {
            rebasing: true,
            ..OpState::default()
        },
        "",
    );
    assert_eq!(model.op_name_now(), "rebase");
    model.kept = None;
    model.settle_op(&OpState::default(), "");
    assert_eq!(model.op_name_now(), "");
}

#[test]
fn a_rebase_that_stopped_on_a_pick_is_one_operation_not_two() {
    let mut model = WorktreeModel::default();
    model.settle_op(
        &OpState {
            rebasing: true,
            cherry_picking: true,
            ..OpState::default()
        },
        "",
    );
    assert_eq!(
        (model.op_text.as_str(), model.op_also.as_str()),
        ("REBASING", "")
    );

    // Nothing standing: no word, which keeps the badge off the band.
    model.settle_op(&OpState::default(), "");
    assert_eq!((model.op_text.as_str(), model.op_also.as_str()), ("", ""));
}

const REBASING: OpState = OpState {
    rebasing: true,
    merging: false,
    cherry_picking: false,
    reverting: false,
    bisecting: false,
    replaying: None,
};

/// A model whose badge a tick stamped `looked` put at `step` of `steps`.
fn ticked(model: &mut WorktreeModel, looked: u64, step: u32, steps: u32) {
    ticked_of(model, looked, (step, steps), "");
}

/// [`ticked`], of the rebase begun from `commits`.
fn ticked_of(model: &mut WorktreeModel, looked: u64, (step, steps): (u32, u32), commits: &str) {
    let feed = Arc::new(Feed::default());
    feed.push_replace(OpProgressMsg {
        op_state: REBASING,
        progress: Some(platitude_core::conflict::Progress {
            current: step,
            total: steps,
        }),
        op_commits: commits.to_string(),
        looked,
    });
    model.progress_feed = Some(feed);
    model.drain_progress();
}

fn status_looked(looked: u64, op_state: OpState, count: Option<(u32, u32)>) -> StateMsg {
    let StateMsg::Status(mut msg) = status(Vec::new()) else {
        unreachable!("status() builds a status")
    };
    msg.looked = looked;
    msg.op_state = op_state;
    msg.progress =
        count.map(|(current, total)| platitude_core::conflict::Progress { current, total });
    StateMsg::Status(msg)
}

/// A status reads the count after its whole `git status`; a tick that
/// looked later lands first, and the status must not take it back.
#[test]
fn a_status_that_looked_before_the_tick_does_not_take_the_count_back() {
    let mut model = WorktreeModel::default();
    ticked(&mut model, 5, 7, 10);
    model.absorb(vec![status_looked(3, REBASING, Some((6, 10)))]);
    assert_eq!((model.op_step, model.op_steps), (7, 10));
    assert_eq!(model.op_text, "REBASING");
}

#[test]
fn a_status_read_before_the_first_marker_does_not_take_the_badge_down() {
    let mut model = WorktreeModel::default();
    ticked(&mut model, 5, 1, 100);
    model.absorb(vec![status_looked(3, OpState::default(), None)]);
    assert_eq!(model.op_text, "REBASING");
    assert_eq!((model.op_step, model.op_steps), (1, 100));
}

#[test]
fn the_status_after_the_write_ends_the_badge() {
    let mut model = WorktreeModel::default();
    ticked(&mut model, 5, 9, 10);
    model.absorb(vec![status_looked(8, OpState::default(), None)]);
    assert_eq!(model.op_text, "");
    assert_eq!((model.op_step, model.op_steps), (0, 0));
}

/// A status naming the stopped operation's two sides.
fn with_sides(msg: StateMsg, ours: &str, theirs: &str) -> StateMsg {
    let StateMsg::Status(mut status) = msg else {
        panic!("a status message");
    };
    status.sides = platitude_core::conflict::Sides {
        ours: ours.to_string(),
        theirs: theirs.to_string(),
    };
    StateMsg::Status(status)
}

/// A status of an operation stopped with HEAD at `head`, told apart by
/// `commits`.
fn stopped_at(op_state: OpState, head: &str, commits: &str) -> StateMsg {
    let StateMsg::Status(mut msg) = status(Vec::new()) else {
        unreachable!("status() builds a status")
    };
    Arc::make_mut(&mut msg.status).branch_oid = crate::encode::oid_arg(head);
    msg.op_state = op_state;
    msg.op_commits = commits.to_string();
    StateMsg::Status(msg)
}

/// A cherry-pick of several commits counts no step, so its next stop is
/// told by the commit it is on, with HEAD moved where the one before was
/// committed and left where it was skipped — once each, at the status:
/// HEAD's own report ahead of it moves nothing.
#[test]
fn a_picks_next_stop_is_another_stop() {
    let picking = OpState {
        cherry_picking: true,
        ..OpState::default()
    };
    let mut model = WorktreeModel::default();
    model.absorb(vec![head(ROOT, 1), stopped_at(picking, ROOT, ONE)]);
    let first = model.op_stop.clone();
    assert!(!first.is_empty());
    model.absorb(vec![stopped_at(picking, ROOT, ONE)]);
    assert_eq!(model.op_stop, first, "read again, the same stop");
    model.absorb(vec![with_sides(
        stopped_at(picking, ROOT, ONE),
        "main",
        "made-since",
    )]);
    assert_eq!(model.op_stop, first, "whatever git calls the commit");

    model.absorb(vec![head(NEXT, 2)]);
    assert_eq!(model.op_stop, first, "half of the next one is none yet");
    model.absorb(vec![stopped_at(picking, NEXT, TWO)]);
    let continued = model.op_stop.clone();
    assert_ne!(continued, first);

    model.absorb(vec![stopped_at(picking, NEXT, THREE)]);
    assert_ne!(model.op_stop, continued, "skipped: HEAD stayed");

    model.absorb(vec![status(Vec::new())]);
    assert_eq!(model.op_stop, "", "nothing stands");
}

/// A rebase's stop is the step on screen, whichever read moved it.
#[test]
fn a_rebases_next_step_is_another_stop() {
    let mut model = WorktreeModel::default();
    model.absorb(vec![status_looked(3, REBASING, Some((1, 3)))]);
    let first = model.op_stop.clone();
    assert!(!first.is_empty());
    ticked(&mut model, 5, 2, 3);
    let ticked_on = model.op_stop.clone();
    assert_ne!(ticked_on, first, "the tick's count");
    model.absorb(vec![status_looked(8, REBASING, Some((3, 3)))]);
    assert_ne!(model.op_stop, ticked_on, "the status's");
}

/// The commit a rebase stopped on to have it edited, amended in a terminal:
/// the rebase stays on its step with the commits it is told apart by as they
/// were, so HEAD is all that tells the two stops apart.
#[test]
fn a_commit_amended_where_a_rebase_stopped_is_another_stop() {
    let mut model = WorktreeModel::default();
    model.absorb(vec![stopped_at(REBASING, ROOT, ONE)]);
    let first = model.op_stop.clone();
    assert!(!first.is_empty());
    model.absorb(vec![stopped_at(REBASING, NEXT, ONE)]);
    assert_ne!(model.op_stop, first);
}

/// A merge undone outside and begun anew on the same HEAD: the commits are
/// all that tells the two apart.
#[test]
fn a_merge_begun_anew_from_other_commits_is_another_stop() {
    let merging = OpState {
        merging: true,
        ..OpState::default()
    };
    let mut model = WorktreeModel::default();
    model.absorb(vec![stopped_at(merging, ROOT, ONE)]);
    let first = model.op_stop.clone();
    assert_eq!(model.op_commits, ONE);
    model.absorb(vec![stopped_at(merging, ROOT, ONE)]);
    assert_eq!(model.op_stop, first, "read again, the same stop");
    model.absorb(vec![stopped_at(merging, ROOT, TWO)]);
    assert_ne!(model.op_stop, first);
}

/// The commits are of the same read as the step beside them: a status that
/// looked before the tick puts neither back.
#[test]
fn a_tick_says_which_rebase_its_step_is_of() {
    let mut model = WorktreeModel::default();
    ticked_of(&mut model, 5, (1, 3), ONE);
    assert_eq!(model.op_commits, ONE);
    let first = model.op_stop.clone();
    model.absorb(vec![status_looked(3, REBASING, Some((1, 3)))]);
    assert_eq!((model.op_commits.as_str(), &model.op_stop), (ONE, &first));
    ticked_of(&mut model, 6, (1, 3), TWO);
    assert_ne!(model.op_stop, first, "another rebase on the same step");
}

/// A press made on the stop holds to it as it is on screen
/// (`hub::drawn_stop`), whichever read drew it, and on none once nothing
/// stands or the tab stands in another worktree.
#[test]
fn a_press_reads_the_stop_as_it_is_drawn() {
    use platitude_core::integrate::StopSeen;
    let tab = crate::hub::testkit::installed_tab();
    let mut model = WorktreeModel {
        tab_id: tab,
        ..WorktreeModel::default()
    };
    let rebase = |step, commits: &str| StopSeen::of("rebase", step, commits.to_string());
    assert_eq!(crate::hub::drawn_stop(tab), StopSeen::default());
    ticked_of(&mut model, 5, (1, 3), ONE);
    assert_eq!(crate::hub::drawn_stop(tab), rebase(1, ONE), "a tick's");
    let merging = OpState {
        merging: true,
        ..OpState::default()
    };
    model.absorb(vec![stopped_at(merging, ROOT, TWO)]);
    assert_eq!(
        crate::hub::drawn_stop(tab),
        rebase(1, ONE),
        "read before it"
    );
    ticked_of(&mut model, 6, (2, 3), ONE);
    assert_eq!(crate::hub::drawn_stop(tab), rebase(2, ONE));

    let mut model = WorktreeModel {
        tab_id: tab,
        ..WorktreeModel::default()
    };
    model.absorb(vec![stopped_at(merging, ROOT, TWO)]);
    let merge = StopSeen::of("merge", 0, TWO.to_string());
    assert_eq!(crate::hub::drawn_stop(tab), merge, "a status's");
    model.absorb(vec![status(Vec::new())]);
    assert_eq!(crate::hub::drawn_stop(tab), StopSeen::default(), "none");

    model.absorb(vec![stopped_at(merging, ROOT, TWO)]);
    assert_eq!(crate::hub::drawn_stop(tab), merge);
    model.forget_the_worktree();
    assert_eq!(crate::hub::drawn_stop(tab), StopSeen::default(), "left");
}

/// The side named for the branch HEAD is on is current, whichever side
/// it is; detached, neither is — a rebase names the branch it is onto.
#[test]
fn a_side_is_current_where_head_is_on_its_branch() {
    let currents = |model: &WorktreeModel| (model.side_ours_current, model.side_theirs_current);
    let mut model = WorktreeModel::default();
    model.absorb(vec![
        head(ROOT, 1),
        with_sides(status(Vec::new()), "main", "feat"),
    ]);
    assert_eq!(currents(&model), (true, false));
    model.absorb(vec![with_sides(status(Vec::new()), "feat", "main")]);
    assert_eq!(currents(&model), (false, true));
    model.absorb(vec![head_detached(NEXT, "", 2)]);
    assert_eq!(currents(&model), (false, false), "detached, no branch is");
    model.absorb(vec![with_sides(status(Vec::new()), "", "")]);
    assert_eq!(currents(&model), (false, false), "no name is no branch");
    model.absorb(vec![
        head(ROOT, 3),
        with_sides(status(Vec::new()), "main", "feat"),
    ]);
    model.forget_the_worktree();
    assert_eq!(currents(&model), (false, false));
}

/// Each field lands in its own seat of the records: a value apart per
/// field, and every flag up, so two swapped seats cannot pass.
#[test]
fn the_records_carry_each_field_in_its_own_seat() {
    let model = WorktreeModel {
        branch: "feature/日本語".into(),
        detached: true,
        head_oid: ROOT.into(),
        op_text: "REBASING".into(),
        op_name: "rebase".into(),
        op_editing: true,
        moves_blocked: true,
        conflict_count: 2,
        upstream: "origin/feature/日本語".into(),
        counts_settled: true,
        status: Arc::new(WorktreeStatus {
            upstream_counts: Some(platitude_core::AheadBehind::default()),
            ..WorktreeStatus::default()
        }),
        pull_blocked: true,
        moved_branch: "release/日本語".into(),
        kept: Some(KeptBranch {
            branch: "release/日本語".into(),
            by: Keeper::Bisect,
        }),
        unborn: true,
        hard_reset_takes: 3,
        hard_reset_not_copied: true,
        head_reached_elsewhere: true,
        stash_standing: "conflicts".into(),
        not_copied: vec!["big.psd".into()],
        discard_stuck: vec!["staged:big.psd".into()],
        stash_stuck: vec!["big.psd".into()],
        ..WorktreeModel::default()
    };
    let standing = platitude_core::offers::TreeStanding {
        branch: "feature/日本語".into(),
        detached: true,
        head_oid: ROOT.into(),
        op_text: "REBASING".into(),
        op_editing: true,
        moves_blocked: true,
        upstream: "origin/feature/日本語".into(),
        upstream_counted: true,
        upstream_here: false,
        diverged: true,
        kept: Some(KeptBranch {
            branch: "release/日本語".into(),
            by: Keeper::Bisect,
        }),
    };
    assert_eq!(*model.standing(), standing);
    assert_eq!(
        *model.reading(),
        crate::encode::TreeReading {
            standing,
            op_name: "rebase".into(),
            conflict_count: 2,
            unborn: true,
            hard_reset_takes: 3,
            hard_reset_not_copied: true,
            head_reached_elsewhere: true,
            stash_standing: "conflicts".into(),
            not_copied: vec!["big.psd".into()],
            discard_stuck: vec!["staged:big.psd".into()],
            stash_stuck: vec!["big.psd".into()],
        }
    );
}

/// A file changed on one side and an untracked one, as git reports them
/// before any press, the status having looked at `looked`.
fn pending_at(looked: u64) -> StateMsg {
    let StateMsg::Status(mut status) = status(vec![
        StatusItem::Tracked {
            staged: '.',
            unstaged: 'M',
            path: "b.txt".to_string(),
            orig_path: None,
        },
        StatusItem::Untracked {
            path: "u.txt".to_string(),
        },
    ]) else {
        panic!("a status message");
    };
    status.looked = looked;
    StateMsg::Status(status)
}

fn counted(model: &WorktreeModel) -> (i32, i32, i32) {
    (
        model.staged_count,
        model.unstaged_count,
        model.untracked_count,
    )
}

/// The counts — the Commit button's file count among them — follow the rows
/// the lists draw: a press out over the status moves them on the turn it
/// moves the rows (`restage` → `tally`), and refused it takes them back. A
/// whole bucket's press, which asks the disk nothing: the hub here has no
/// session to ask.
#[test]
fn the_counts_follow_a_press_drawn_over_the_status() {
    let tab = crate::hub::testkit::installed_tab();
    let mut model = WorktreeModel {
        tab_id: tab,
        ..WorktreeModel::default()
    };
    model.absorb(vec![head(ROOT, 1), pending_at(1)]);
    assert_eq!(counted(&model), (0, 1, 1));

    crate::hub::stage_ahead(tab, |ahead| {
        ahead.asked(crate::ops::Side::Stage, crate::ops::Reach::All, Some(7))
    });
    assert!(model.tally(), "the press moved the counts");
    assert_eq!(counted(&model), (2, 0, 0));

    crate::hub::stage_ahead(tab, |ahead| ahead.answered(7, true, 0));
    assert!(model.tally(), "refused, they come back");
    assert_eq!(counted(&model), (0, 1, 1));
}

/// The status the counts take is one of the four drawings a landed press
/// waits for (`ops::Reader::Counts`): let go once it, too, has looked past
/// the write.
#[test]
fn the_counts_reading_is_one_a_landed_press_waits_for() {
    use crate::ops::Reader;
    let tab = crate::hub::testkit::installed_tab();
    let mut model = WorktreeModel {
        tab_id: tab,
        ..WorktreeModel::default()
    };
    crate::hub::stage_ahead(tab, |ahead| {
        ahead.asked(crate::ops::Side::Stage, crate::ops::Reach::All, Some(7))
    });
    crate::hub::stage_ahead(tab, |ahead| ahead.answered(7, false, 41));
    for reader in [Reader::Conflicts, Reader::Unstaged, Reader::Staged] {
        crate::hub::status_drawn(tab, reader, 42);
    }
    assert!(crate::hub::stage_ahead(tab, |ahead| ahead.unseen()));
    model.absorb(vec![head(ROOT, 1), pending_at(42)]);
    assert!(
        !crate::hub::stage_ahead(tab, |ahead| ahead.unseen()),
        "let go on the counts' own drawing"
    );
}

/// A press drawn over the status settles what the tree's offers read off the
/// counts on the press's own turn, as the status after it would
/// (`restage` → `settle`) — `--skip`'s freedom among them
/// (`offers::skip_is_free`): a step holding one staged addition is not free
/// to leave out, and once that addition is drawn unstaged it is. A drawing
/// reads nothing: the tree's read count stays where the status left it.
#[test]
fn a_press_drawn_over_the_status_settles_the_offers_and_reads_nothing() {
    let tab = crate::hub::testkit::installed_tab();
    let mut model = WorktreeModel {
        tab_id: tab,
        ..WorktreeModel::default()
    };
    model.absorb(vec![
        head(ROOT, 1),
        status(vec![StatusItem::Tracked {
            staged: 'A',
            unstaged: '.',
            path: "new.txt".to_string(),
            orig_path: None,
        }]),
    ]);
    assert!(!model.op_skip_free, "the step's addition would be lost");
    let read = model.tree_revision;

    crate::hub::stage_ahead(tab, |ahead| {
        ahead.asked(crate::ops::Side::Unstage, crate::ops::Reach::All, Some(7))
    });
    model.restage();
    assert_eq!(counted(&model), (0, 0, 1), "drawn back untracked");
    assert!(model.op_skip_free, "settled off the drawn counts");
    assert_eq!(model.tree_revision, read, "a drawing is no read");
}
