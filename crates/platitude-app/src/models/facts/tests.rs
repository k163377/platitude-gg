use super::{GitFacts, file_lines, name_fault};

use crate::encode::{CommitStand, CommitsHere, MenuAnswer, One, Optional, PushRecord};
use crate::models::nav::{
    BranchUpstream, CardRecord, NewWorktree, RowLead, RowReach, TagMenu, WorktreeRow,
};
use platitude_core::menu::{History, Nowhere, Placing, Shallow};
use platitude_core::offers::{BranchFar, Leads, TagFar, Tracks, TreeStanding};
use platitude_core::remote::Owning;
use platitude_core::worktrees::{Keeper, KeptBranch};

/// On `main` at a commit of its own, tracking `origin/main`.
fn tree() -> One<TreeStanding> {
    One::new(TreeStanding {
        branch: "main".into(),
        head_oid: "2222222222222222222222222222222222222222".into(),
        upstream: "origin/main".into(),
        ..TreeStanding::default()
    })
}

/// The whole reading a menu stands on, `standing` the part its rules read,
/// with nothing uncommitted and nothing besides the branch holding its tip.
fn reading(standing: One<TreeStanding>) -> crate::encode::Reading {
    One::new(crate::encode::TreeReading {
        standing: (*standing).clone(),
        ..crate::encode::TreeReading::default()
    })
}

/// A row's commit, `ab…`, of which the graph says nothing more.
fn committed() -> CommitStand {
    CommitStand {
        oid: crate::encode::oid_arg(&"ab".repeat(20)),
        ..CommitStand::default()
    }
}

/// What one stand of a menu is asked with, by each model's name for its
/// answer: by default a row of the left pane naming nothing, at
/// [`committed`] on [`tree`], the tab open and nothing else known.
struct Ask<'a> {
    seen: &'a str,
    open: bool,
    tree: crate::encode::Reading,
    lead: RowLead,
    card: Optional<CardRecord>,
    commit: CommitStand,
    reader: Optional<RowLead>,
    reader_counts: Optional<platitude_core::AheadBehind>,
    push: Optional<PushRecord>,
    here: CommitsHere,
}

impl Default for Ask<'_> {
    fn default() -> Self {
        Self {
            seen: "listed",
            open: true,
            tree: reading(tree()),
            lead: RowLead::default(),
            card: Optional::none(),
            commit: committed(),
            reader: Optional::none(),
            reader_counts: Optional::none(),
            push: Optional::none(),
            here: CommitsHere::default(),
        }
    }
}

impl Ask<'_> {
    /// The menu on that stand, no write out.
    fn menu(self) -> MenuAnswer {
        (*GitFacts.menu_on(
            self.seen.to_string(),
            self.open,
            self.tree,
            One::new(self.lead),
            self.card,
            One::new(self.commit),
            self.reader,
            self.reader_counts,
            self.push,
            One::new(self.here),
            Vec::new(),
        ))
        .clone()
    }
}

/// What the refs say of a row landing on the listed local branch `name`.
fn reaching(name: &str, owning: Owning) -> RowReach {
    RowReach {
        local: name.into(),
        local_listed: true,
        owning,
        at: String::new(),
    }
}

/// The row `topic`, out in the worktree `other` under a lock, with a
/// place for one of its own; its upstream `origin/topic` is `origin`'s
/// from a branch.
fn held_topic() -> RowLead {
    RowLead {
        kind: "branch".into(),
        full: "topic".into(),
        reach: reaching("topic", Owning::Branch),
        leads: Leads::Holder,
        path: "C:/work/other".into(),
        called: "other".into(),
        card: Some(WorktreeRow {
            name: "other".into(),
            full: "C:/work/other".into(),
            branch: "topic".into(),
            change: crate::models::nav::LOCKED.into(),
            reason: "on a stick".into(),
            wont_open: String::new(),
            head: String::new(),
            kept_by: String::new(),
            stopped: false,
        }),
        placing: Placing::Beside { taken: false },
        place: Some(NewWorktree {
            path: "C:/work/repo.worktrees/topic".into(),
            name: "topic".into(),
            ..NewWorktree::default()
        }),
        ..RowLead::default()
    }
}

/// `topic`'s card: tracking `origin/topic`, with a commit of its own.
fn topic_card() -> Optional<CardRecord> {
    Optional::some(CardRecord::Branch(BranchUpstream {
        far: Some(BranchFar {
            tracks: Tracks::Together,
            has_remote: true,
            ahead: 1,
        }),
        counterpart: "origin/topic".into(),
        upstream: "origin/topic".into(),
        ..BranchUpstream::default()
    }))
}

/// The menu on one stand of `lead`'s row of the left pane at the commit
/// `ab…`, `card` its card's record and `push` its push.
fn menu_of(lead: RowLead, card: Optional<CardRecord>, push: Optional<PushRecord>) -> MenuAnswer {
    menu_seen("listed", lead, card, push)
}

/// The same, the row right-clicked named by its entrance's word.
fn menu_seen(
    seen: &str,
    lead: RowLead,
    card: Optional<CardRecord>,
    push: Optional<PushRecord>,
) -> MenuAnswer {
    Ask {
        seen,
        lead,
        card,
        push,
        ..Ask::default()
    }
    .menu()
}

/// Why `row` is greyed on `menu` (empty while live); `None` where the
/// menu has no such row.
fn why_of<'a>(menu: &'a MenuAnswer, row: &str) -> Option<&'a str> {
    menu.lines
        .iter()
        .find(|line| line.word == row)
        .map(|line| line.why.as_str())
}

/// The greyed rows of `menu` and why.
fn greyed(menu: &MenuAnswer) -> Vec<(&str, &str)> {
    menu.lines
        .iter()
        .filter(|line| !line.why.is_empty())
        .map(|line| (line.word.as_str(), line.why.as_str()))
        .collect()
}

/// One stand answers every row of a ref's menu off the row's lead and
/// its card's record (`menu::lines`): here a branch another worktree has
/// out under a lock, tracking `origin/topic` with a commit of its own —
/// the rows its holder and the lock grey, and what a press sends.
#[test]
fn a_refs_menu_is_answered_whole_for_one_stand() {
    let lead = held_topic();
    let push = |state: &str| {
        Optional::some(PushRecord {
            state: state.into(),
            ..PushRecord::default()
        })
    };
    let menu = menu_of(lead.clone(), topic_card(), push("ready"));
    assert_eq!(
        menu.words(),
        [
            "branch-here",
            "reach",
            "merge",
            "rebase",
            "pull",
            "push",
            "delete-branch",
            "delete-remote-branch",
            "delete-both",
            "set-upstream",
            "unset-upstream",
            "hide-branch",
            "worktree-here",
            "worktree-add",
            "remove-worktree",
            "hide-worktree",
            "tag-here",
        ]
    );
    assert_eq!(
        greyed(&menu),
        [
            ("pull", "held"),
            ("delete-branch", "held"),
            ("delete-both", "held"),
            ("worktree-add", "held"),
            ("remove-worktree", "locked"),
        ]
    );
    assert_eq!(
        (
            menu.switch_asks,
            menu.upstream_where.as_str(),
            menu.pull_runs.as_str(),
            menu.worktree_add.as_str()
        ),
        (false, "remote", "aside", "branch"),
        "the pull row reads the card's record as the row's own far side"
    );
    let clean = menu_of(lead.clone(), topic_card(), push("clean"));
    assert_eq!(why_of(&clean, "push"), Some("clean"), "its push record");
    let unread = menu_of(lead.clone(), topic_card(), Optional::none());
    assert_eq!(
        why_of(&unread, "push"),
        Some("unread"),
        "no record is no answer of where the branch goes"
    );
    let press = GitFacts.switch_move(One::new(lead), tree());
    assert_eq!(
        (press.action.as_str(), press.checkout.clone()),
        ("holder", None),
        "the press opens the holder and sends no checkout"
    );
}

/// A remote row hands core its reader — the branch its line names, as that
/// branch's own row leads, and the counts the row carries for it
/// (`NavSectionModel.trackedBy` / `leadOf` / `countsOf`), whatever the
/// branch the row lands on: its `pull` row moves that branch, greyed as the
/// branch's own row is — here, for the worktree holding it. Handed none,
/// the row has no pull.
#[test]
fn a_remote_rows_pull_reads_the_branch_its_line_names() {
    let lead = RowLead {
        kind: "remote".into(),
        full: "origin/solo".into(),
        reach: RowReach {
            local_listed: false,
            ..reaching("solo", Owning::Branch)
        },
        leads: Leads::Nowhere,
        card: None,
        ..held_topic()
    };
    let menu = |reader: Optional<RowLead>| -> MenuAnswer {
        Ask {
            lead: lead.clone(),
            card: Optional::some(CardRecord::Branch(BranchUpstream::default())),
            reader,
            reader_counts: Optional::some(platitude_core::AheadBehind {
                ahead: 0,
                behind: 2,
            }),
            ..Ask::default()
        }
        .menu()
    };
    let mywork = |leads| RowLead {
        full: "mywork".into(),
        reach: reaching("mywork", Owning::Branch),
        leads,
        ..held_topic()
    };
    let held = menu(Optional::some(mywork(Leads::Holder)));
    assert_eq!(
        (why_of(&held, "pull"), held.pull_runs.as_str()),
        (Some("held"), "aside")
    );
    let free = menu(Optional::some(mywork(Leads::Nowhere)));
    assert_eq!(
        (why_of(&free, "pull"), free.pull_runs.as_str()),
        (Some(""), "aside")
    );
    let unread = menu(Optional::none());
    assert_eq!(
        (why_of(&unread, "pull"), unread.pull_runs.as_str()),
        (None, "")
    );
}

/// What a worktree has out, read off its listing: gone where the listing
/// holds it no more, on no branch where it names none, on another branch
/// where it names another — a rename half read among them
/// (`menu::worktree_left`).
#[test]
fn a_worktrees_listing_reads_into_what_it_has_out() {
    let left =
        |present, out: &str| GitFacts.worktree_left("topic".to_string(), present, out.to_string());
    assert!(left(false, ""), "gone");
    assert!(left(true, ""), "detached");
    assert!(!left(true, "topic"), "still out");
    assert!(left(true, "topic-b"), "a rename half read");
    assert!(left(true, "zz-other"), "switched");
}

/// A graph row's commit the graph says is off the history of HEAD's
/// branch greys its rewrites; where it cannot say, they stay live. In it, a
/// rebase onto it greys down a straight line alone, and a merge either way.
/// Off the two words the worktree's row says: its state, and why it will not
/// open. Only what git lists keeps the box shut; a worktree refused on the way
/// in and listed whole is git's to turn down.
#[test]
fn a_worktrees_folder_is_renamed_by_what_its_row_says() {
    let of = |state: &str, why: &str| GitFacts.worktree_rename(state.into(), why.into());
    assert_eq!(of("", ""), "box");
    assert_eq!(of("", "not-a-worktree"), "box");
    assert_eq!(of("MAIN", ""), "");
    assert_eq!(of("LOCKED", "gone"), "locked");
    assert_eq!(of("PRUNABLE", "gone"), "gone");
    assert_eq!(of("PRUNABLE", "not-a-worktree"), "not-a-worktree");
}

#[test]
fn a_graph_row_reads_how_heads_branch_has_it() {
    let why = |history: Option<History>, row: &str| {
        let menu = Ask {
            seen: "graph",
            commit: CommitStand {
                history,
                ..committed()
            },
            ..Ask::default()
        }
        .menu();
        why_of(&menu, row).map(str::to_string)
    };
    assert_eq!(
        why(Some(History::Off), "squash"),
        Some("off-branch".to_string())
    );
    assert_eq!(why(Some(History::Straight), "squash"), Some(String::new()));
    assert_eq!(
        why(None, "squash"),
        Some(String::new()),
        "the window cannot say"
    );
    assert_eq!(
        why(Some(History::Straight), "rebase"),
        Some("in-history".to_string())
    );
    assert_eq!(
        why(Some(History::PastMerge), "rebase"),
        Some(String::new()),
        "laid again"
    );
    assert_eq!(
        why(Some(History::PastMerge), "merge"),
        Some("in-history".to_string())
    );
    assert_eq!(
        why(Some(History::Straight), "cherry-pick"),
        Some(String::new())
    );
}

/// What a graph row's drop and `--hard` take beyond their words is read off
/// the whole reading the menu stands on (`WorktreeModel.reading`), and said
/// on their lines (`menu::Warn::word`): the drop is held while nothing but
/// the branch holds its tip, and `--hard` takes uncommitted changes where
/// tracked files hold some.
#[test]
fn a_graph_rows_drop_and_hard_reset_say_what_the_reading_has_them_take() {
    let warns = |held_elsewhere: bool, takes: i32| {
        let menu = Ask {
            seen: "graph",
            tree: One::new(crate::encode::TreeReading {
                head_reached_elsewhere: held_elsewhere,
                hard_reset_takes: takes,
                ..(*reading(tree())).clone()
            }),
            commit: CommitStand {
                history: Some(History::Straight),
                ..committed()
            },
            ..Ask::default()
        }
        .menu();
        menu.lines
            .iter()
            .filter(|line| !line.warn.is_empty())
            .map(|line| (line.word.clone(), line.warn.clone()))
            .collect::<Vec<_>>()
    };
    let pair = |word: &str, warn: &str| (word.to_string(), warn.to_string());
    assert_eq!(warns(false, 0), [pair("drop", "only-holder")]);
    assert_eq!(warns(true, 2), [pair("reset-hard", "uncommitted")]);
}

/// While the branch HEAD is on has no commit yet, as the tree's reading
/// says it (no commit beside a branch), another branch's row greys its
/// rebase saying so — git has no HEAD to start from — and keeps its
/// merge live: into an unborn branch git takes it to the commit.
#[test]
fn a_branch_row_greys_its_rebase_while_heads_branch_has_no_commit() {
    let menu = |head_oid: &str| {
        let tree = One::new(TreeStanding {
            branch: "topic".into(),
            head_oid: head_oid.into(),
            ..TreeStanding::default()
        });
        let lead = RowLead {
            kind: "branch".into(),
            full: "main".into(),
            reach: reaching("main", Owning::Branch),
            placing: Placing::Beside { taken: false },
            ..RowLead::default()
        };
        Ask {
            tree: reading(tree),
            lead,
            ..Ask::default()
        }
        .menu()
    };
    let unborn = menu("");
    assert_eq!(why_of(&unborn, "rebase"), Some("head-unborn"));
    assert_eq!(why_of(&unborn, "merge"), Some(""));
    let born = menu(&"22".repeat(20));
    assert_eq!(why_of(&born, "rebase"), Some(""));
}

/// A row with no commit — a branch with none yet — greys what is made on
/// one, saying so; a commit makes it live.
#[test]
fn a_row_with_no_commit_greys_what_is_made_on_one() {
    let made_on = |commit: CommitStand| {
        let menu = Ask {
            lead: held_topic(),
            card: topic_card(),
            commit,
            ..Ask::default()
        }
        .menu();
        (
            why_of(&menu, "branch-here").map(str::to_string),
            why_of(&menu, "worktree-here").map(str::to_string),
        )
    };
    let live = (Some(String::new()), Some(String::new()));
    let none = (Some("no-commits".into()), Some("no-commits".into()));
    assert_eq!(made_on(committed()), live);
    assert_eq!(made_on(CommitStand::default()), none);
}

/// A graph row naming no ref — or naming one by a kind no menu names
/// itself by — has the rows of its commit, the discard log's entry only
/// what adds; a row of the left pane naming none has no menu, and a word
/// no entrance says answers none.
#[test]
fn a_row_naming_no_ref_has_its_commits_rows() {
    for (kind, full) in [("", ""), ("head", "HEAD")] {
        let lead = || RowLead {
            kind: kind.into(),
            full: full.into(),
            placing: Placing::Beside { taken: false },
            ..RowLead::default()
        };
        let rows = |seen: &str| -> Vec<String> {
            let menu = menu_seen(seen, lead(), Optional::none(), Optional::none());
            menu.words().into_iter().map(String::from).collect()
        };
        assert_eq!(
            rows("graph"),
            [
                "branch-here",
                "cherry-pick",
                "revert",
                "squash",
                "drop",
                "rebase-interactive",
                "merge",
                "rebase",
                "reset-soft",
                "reset-mixed",
                "reset-hard",
                "worktree-here",
                "tag-here"
            ],
            "{kind:?} names no ref"
        );
        assert_eq!(
            rows("provisional"),
            ["branch-here", "cherry-pick", "worktree-here", "tag-here"],
            "{kind:?} on the discard log's entry"
        );
        assert!(rows("listed").is_empty(), "{kind:?} listed");
        assert!(rows("graf").is_empty(), "{kind:?} by no word");
    }
}

/// Another worktree's row has its door and its changes brought here,
/// reading this tree's conflicts off the whole reading and that
/// worktree's off the row's count; a tab still opening greys both rows.
#[test]
fn a_carried_menu_reads_both_sides_conflicts() {
    let menu = |open: bool, here: i32, there: i32| {
        let reading = crate::encode::Reading::new(crate::encode::TreeReading {
            conflict_count: here,
            ..crate::encode::TreeReading::default()
        });
        (*GitFacts.carried_menu(open, reading, there, Vec::new())).clone()
    };
    let clean = menu(true, 0, 0);
    assert_eq!(clean.words(), ["reach", "apply-changes"]);
    assert_eq!(clean.whys(), ["", ""]);
    assert_eq!(
        why_of(&menu(true, 1, 0), "apply-changes"),
        Some("conflicts-here")
    );
    assert_eq!(
        why_of(&menu(true, 0, 2), "apply-changes"),
        Some("conflicts-there")
    );
    let opening = menu(false, 0, 0);
    assert_eq!(opening.words(), ["reach", "apply-changes"]);
    assert_eq!(opening.whys(), ["opening", "opening"]);
}

/// The chosen files' menu has the rows of every section the choice
/// reaches — a word no section has chooses nothing —, greys `stash` off
/// the reading's stash standing, and greys every row before that is
/// read; no file chosen answers no rows.
#[test]
fn a_files_menu_reads_the_sections_chosen_and_the_trees_stash() {
    let menu_in = |open: bool, sections: &[&str], stash: &str| {
        let sections = sections.iter().map(|section| section.to_string()).collect();
        let tree = One::new(crate::encode::TreeReading {
            stash_standing: stash.to_string(),
            ..crate::encode::TreeReading::default()
        });
        (*GitFacts.files_menu(open, sections, tree, Vec::new(), false, false)).clone()
    };
    let menu = |sections: &[&str], stash: &str| menu_in(true, sections, stash);
    let mixed = menu(&["conflicts", "unstaged"], "conflicts");
    assert_eq!(
        mixed.words(),
        [
            "keep-ours",
            "take-theirs",
            "merge-tool",
            "stash-files",
            "discard"
        ]
    );
    assert_eq!(greyed(&mixed), [("stash-files", "conflicts-here")]);
    assert_eq!(
        menu(&["untracked", "staged"], "ready").words(),
        ["stash-files", "discard"]
    );
    assert_eq!(
        menu(&["conflicts", "elsewhere"], "ready").words(),
        ["keep-ours", "take-theirs", "merge-tool", "stash-files"],
        "a word no section has is no change chosen"
    );
    assert_eq!(
        why_of(&menu(&["unstaged"], "unborn"), "stash-files"),
        Some("no-commits")
    );
    let unread = menu(&["unstaged"], "");
    assert!(
        unread.whys().iter().all(|why| *why == "opening"),
        "{unread:?}"
    );
    let opening = menu_in(false, &["unstaged"], "ready");
    assert_eq!(opening.words(), ["stash-files", "discard"]);
    assert_eq!(
        opening.whys(),
        ["opening", "opening"],
        "a tab still opening"
    );
    assert!(menu(&[], "ready").lines.is_empty());
    assert!(menu(&["elsewhere"], "ready").lines.is_empty());
}

/// The tree's stash meeting a file git cannot stash for want of Git LFS
/// greys a file row's `stash` only where the choice takes that file —
/// `stash push -- <paths>` takes nothing else; what greys every push
/// still does. The discard greys off its own word.
#[test]
fn a_files_stash_greys_for_git_lfs_only_where_the_choice_takes_the_file() {
    let menu = |stash: &str, discard_stuck: bool, stash_stuck: bool| {
        let tree = One::new(crate::encode::TreeReading {
            stash_standing: stash.to_string(),
            ..crate::encode::TreeReading::default()
        });
        let sections = vec!["unstaged".to_string()];
        (*GitFacts.files_menu(true, sections, tree, Vec::new(), discard_stuck, stash_stuck)).clone()
    };
    assert!(greyed(&menu("lfs-stuck", false, false)).is_empty());
    assert_eq!(
        greyed(&menu("lfs-stuck", false, true)),
        [("stash-files", "lfs-stuck")]
    );
    assert_eq!(
        greyed(&menu("lfs-stuck", true, false)),
        [("discard", "lfs-stuck")]
    );
    assert_eq!(
        greyed(&menu("conflicts", false, false)),
        [("stash-files", "conflicts-here")]
    );
}

/// The mark greys on the remote the keys already name, and on no other;
/// a tab still opening greys every row.
#[test]
fn a_remote_menu_greys_the_mark_on_the_marked_remote() {
    let menu = |open: bool, remote: &str, marked: &str| {
        (*GitFacts.remote_menu(open, remote.to_string(), marked.to_string(), Vec::new())).clone()
    };
    assert_eq!(
        menu(true, "origin", "").words(),
        ["remote-url", "mark-origin", "remove-remote", "hide-remote"]
    );
    assert_eq!(
        greyed(&menu(true, "origin", "origin")),
        [("mark-origin", "already-origin")]
    );
    assert!(greyed(&menu(true, "fork", "origin")).is_empty());
    assert!(
        menu(false, "fork", "origin")
            .whys()
            .iter()
            .all(|why| *why == "opening")
    );
}

/// A tag's row reads its card's record as its far side; a closed tab
/// greys every row under one reason; an operation stopped in this tree
/// greys a new worktree on the branch it holds.
#[test]
fn a_ref_menu_reads_a_tag_card_a_closed_tab_and_a_stopped_tree() {
    let tag_push = |push_remote: &str| {
        let lead = RowLead {
            kind: "tag".into(),
            full: "v1".into(),
            ..RowLead::default()
        };
        let card = Optional::some(CardRecord::Tag(TagMenu {
            far: TagFar {
                push_remote: push_remote.into(),
                ..TagFar::default()
            },
            ..TagMenu::default()
        }));
        why_of(&menu_of(lead, card, Optional::none()), "push-tag").map(str::to_string)
    };
    assert_eq!(
        tag_push("origin"),
        Some(String::new()),
        "a remote to send to"
    );
    assert_eq!(
        tag_push("").as_deref(),
        Some("no-remote"),
        "no remote: greyed"
    );

    // Out nowhere, with a place to make a worktree for it.
    let topic = RowLead {
        kind: "branch".into(),
        full: "topic".into(),
        reach: reaching("topic", Owning::Branch),
        placing: Placing::Beside { taken: false },
        place: held_topic().place,
        ..RowLead::default()
    };
    let menu = |open: bool, standing: One<TreeStanding>| {
        Ask {
            open,
            tree: reading(standing),
            lead: topic.clone(),
            card: topic_card(),
            ..Ask::default()
        }
        .menu()
    };
    let open = menu(true, tree());
    assert_eq!(
        (why_of(&open, "merge"), why_of(&open, "worktree-here")),
        (Some(""), Some(""))
    );
    let closed = menu(false, tree());
    assert!(
        !closed.lines.is_empty() && closed.whys().iter().all(|why| *why == "opening"),
        "every row greys while the tab opens: {:?}",
        closed.whys()
    );
    // Kept by a rebase stopped here, as HEAD's reading names it.
    let rebasing = One::new(TreeStanding {
        detached: true,
        kept: Some(KeptBranch {
            branch: "topic".into(),
            by: Keeper::Rebase,
        }),
        ..TreeStanding::default()
    });
    let stopped = menu(true, rebasing);
    assert_eq!(why_of(&stopped, "worktree-add"), Some("rebasing"));
    assert_eq!(why_of(&stopped, "delete-branch"), Some("rebasing"));
}

/// The same row with no worktree card, no place to make one and no card
/// record: nothing to take away or read over there, and the rows that
/// make a worktree greyed for want of a place — saying why there is none,
/// or that where is not read yet.
#[test]
fn a_row_with_nowhere_to_go_greys_what_needs_a_place() {
    for (placing, why) in [
        (Placing::Nowhere(Nowhere::Root), "root"),
        (Placing::Nowhere(Nowhere::Bare), "bare"),
        (Placing::Unread, "worktrees-unread"),
    ] {
        let nowhere = RowLead {
            card: None,
            leads: Leads::Nowhere,
            placing,
            place: None,
            ..held_topic()
        };
        let menu = menu_of(nowhere, Optional::none(), Optional::none());
        assert_eq!(
            (
                menu.upstream_where.as_str(),
                menu.pull_runs.as_str(),
                why_of(&menu, "pull")
            ),
            ("", "", None),
            "no card record, nothing read over there"
        );
        assert_eq!(
            (
                why_of(&menu, "worktree-here"),
                why_of(&menu, "worktree-add"),
                why_of(&menu, "remove-worktree")
            ),
            (Some(why), Some(why), None),
            "nowhere to make one, and no worktree to take away"
        );
    }
}

/// A remote row's lead says whose its reading is (`RowReach::owning`, off
/// `NavSectionModel.reachOf`), and the menu reads it whole: on `gone/main`,
/// its remote out of the configuration, only the delete over there greys
/// for it — the same one, in its own word, on a reading two remotes fetch
/// into; on `prs/12`, fetched from no branch, only the delete over there
/// greys too; the row its remote owns from a branch has it live. A press
/// on any of them makes the local branch at the commit the row showed
/// (`RowReach::at`) — the owners decide only whether git then sets it to
/// track the reading, which the page says when it does not.
#[test]
fn whose_a_reading_is_greys_only_its_delete_over_there_and_every_press_makes_its_branch() {
    use platitude_core::branch::CheckoutTarget;
    let shown = "b".repeat(40);
    let remote = |full: &str, local: &str, owning: Owning| RowLead {
        kind: "remote".into(),
        full: full.into(),
        reach: RowReach {
            local_listed: false,
            at: shown.clone(),
            ..reaching(local, owning)
        },
        placing: Placing::Beside { taken: false },
        ..RowLead::default()
    };
    let pressed = |lead: RowLead| {
        let press = GitFacts.switch_move(One::new(lead), tree());
        (press.action.clone(), press.checkout.clone())
    };
    let made = |full: &str, local: &str| {
        (
            "materialize".to_string(),
            Some(CheckoutTarget::Create {
                local: local.into(),
                at: platitude_core::Oid::from_hex_str(&shown).expect("an object name"),
                reading: platitude_core::remote::TrackingRef::listed(full),
            }),
        )
    };
    let gone = menu_of(
        remote("gone/main", "main", Owning::Nobody),
        Optional::none(),
        Optional::none(),
    );
    assert_eq!(greyed(&gone), [("delete-remote-branch", "unowned")]);
    assert_eq!(
        pressed(remote("gone/main", "main", Owning::Nobody)),
        made("gone/main", "main"),
        "the press makes `main` at the commit the row showed"
    );
    // Two remotes fetching into it greys the same row, for its own reason.
    let shared = menu_of(
        remote("origin/main", "main", Owning::Shared),
        Optional::none(),
        Optional::none(),
    );
    assert_eq!(greyed(&shared), [("delete-remote-branch", "shared")]);
    assert_eq!(
        pressed(remote("origin/main", "main", Owning::Shared)),
        made("origin/main", "main")
    );
    let pull = menu_of(
        remote("prs/12", "12", Owning::Ref),
        Optional::none(),
        Optional::none(),
    );
    assert_eq!(greyed(&pull), [("delete-remote-branch", "branchless")]);
    assert_eq!(
        pressed(remote("prs/12", "12", Owning::Ref)),
        made("prs/12", "12")
    );
    let owned = menu_of(
        remote("origin/feat", "feat", Owning::Branch),
        Optional::none(),
        Optional::none(),
    );
    assert_eq!(
        (
            why_of(&owned, "reach"),
            why_of(&owned, "delete-remote-branch")
        ),
        (Some(""), Some(""))
    );
}

/// A remote row whose local branch is there takes its way through that
/// branch's own row, as its lead says it (`RowReach::local_listed`):
/// `worktree add` greys for it and a press moves it, where the same row
/// with none has both make it.
#[test]
fn a_remote_rows_way_goes_through_the_local_branch_its_lead_says_is_there() {
    let row = |listed: bool| RowLead {
        kind: "remote".into(),
        full: "origin/feat".into(),
        reach: RowReach {
            local_listed: listed,
            at: "b".repeat(40),
            ..reaching("feat", Owning::Branch)
        },
        placing: Placing::Beside { taken: false },
        ..RowLead::default()
    };
    let there = menu_of(row(true), Optional::none(), Optional::none());
    assert_eq!(
        (
            why_of(&there, "worktree-add"),
            there.worktree_add.as_str(),
            GitFacts
                .switch_move(One::new(row(true)), tree())
                .action
                .as_str()
        ),
        (Some("local"), "", "move")
    );
    let none = menu_of(row(false), Optional::none(), Optional::none());
    assert_eq!(
        (
            why_of(&none, "worktree-add"),
            none.worktree_add.as_str(),
            GitFacts
                .switch_move(One::new(row(false)), tree())
                .action
                .as_str()
        ),
        (Some(""), "track", "materialize")
    );
}

/// `worktree remove` greys where the worktree the card stands on holds
/// uncommitted work, as the row's lead says it (`RowLead::card_changed`).
#[test]
fn a_leads_changed_worktree_greys_its_removal() {
    let why = |changed: bool| {
        let lead = RowLead {
            card: held_topic().card.map(|card| WorktreeRow {
                change: String::new(),
                ..card
            }),
            card_changed: changed,
            ..held_topic()
        };
        let menu = menu_of(lead, topic_card(), Optional::none());
        why_of(&menu, "remove-worktree").map(str::to_string)
    };
    assert_eq!(why(true).as_deref(), Some("worktree-changed"));
    assert_eq!(why(false).as_deref(), Some(""));
}

#[test]
fn the_lines_named_start_at_line_one_and_run_forward() {
    assert_eq!(file_lines(7, 7), Some(7..=7));
    assert_eq!(file_lines(10, 20), Some(10..=20));
    assert_eq!(
        file_lines(10, 3),
        Some(10..=10),
        "a last before the first is the first"
    );
    assert_eq!(file_lines(3, 0), Some(3..=3), "as is a last of 0");
    assert_eq!(file_lines(0, 3), None, "there is no line 0");
    assert_eq!(file_lines(-1, 3), None);
    assert_eq!(file_lines(3, -1), None);
}

/// The form's pair is what a write hands git: each half trimmed, the
/// blanks inside kept, a half of blanks alone empty.
#[test]
fn the_identity_given_is_trimmed_as_git_is_handed_it() {
    let given = GitFacts.identity_given("  Ada Lovelace\t".into(), " ".into());
    assert_eq!(given.name, "Ada Lovelace");
    assert_eq!(given.email, "");
}

/// A name box says the rule a name breaks: git's for every ref, the dash and
/// `HEAD` for a branch or a tag alone, and the system's where the refs are
/// files — on no system where they are in a reftable.
#[test]
fn a_name_box_names_the_rule_a_name_breaks() {
    use platitude_core::repo::RefStore::{Files, Reftable};
    let fault = |kind: &str, name: &str| name_fault(kind, name, "", Files, None);
    assert_eq!(fault("remote", "my remote"), "space");
    assert_eq!(fault("branch", "a:b"), "piece::");
    assert_eq!(fault("branch", "a/.b"), "piece:/.");
    assert_eq!(fault("tag", "x.lock"), "ends:.lock");
    assert_eq!(fault("branch", "-x"), "starts:-");
    assert_eq!(fault("tag", "HEAD"), "head");
    assert_eq!(fault("remote", "-x"), "", "git remote add takes it");
    assert_eq!(fault("remote", "HEAD"), "");
    assert_eq!(fault("branch", "x."), "ends:.");
    let windows = |said: &str| {
        if cfg!(windows) {
            said.to_string()
        } else {
            String::new()
        }
    };
    assert_eq!(fault("remote", "x."), windows("ends:."));
    assert_eq!(fault("remote", "con.x"), windows("reserved:con.x"));
    assert_eq!(fault("branch", "a|b"), windows("piece:|"));
    assert_eq!(fault("tag", "x./y"), windows("piece:./"));
    let unit = if cfg!(target_os = "linux") {
        "-bytes"
    } else {
        ""
    };
    assert_eq!(fault("branch", &"a".repeat(251)), format!("long{unit}:250"));
    let parted = format!("{}/x", "a".repeat(256));
    assert_eq!(fault("remote", &parted), format!("long-part{unit}:255"));
    assert_eq!(fault("branch", "a/nul").is_empty(), !cfg!(windows));
    assert_eq!(name_fault("branch", "con", "", Reftable, None), "");
    assert_eq!(name_fault("tag", &"a".repeat(300), "", Reftable, None), "");
    let limit = platitude_core::ref_files::PathLimit {
        common: 60,
        logged: platitude_core::ref_files::Logged::Branches,
    };

    let long = "b".repeat(183);
    assert_eq!(name_fault("branch", &long, "", Files, Some(limit)), "path");
    assert_eq!(name_fault("branch", &long, "", Reftable, Some(limit)), "");
    // A part past the disk's limit inside a path past Windows' is the path.
    let part = "b".repeat(251);
    assert_eq!(name_fault("branch", &part, "", Files, Some(limit)), "path");
    // A remote branch's rename is kept under `refs/remotes/<remote>/`.
    let tracked = "b".repeat(174);
    assert_eq!(name_fault("branch", &tracked, "", Files, Some(limit)), "");
    assert_eq!(
        name_fault("tracking", &tracked, "origin", Files, Some(limit)),
        "path"
    );
}

/// A remote whose name differs from one already there only in letter case is
/// that one's twin; the same name is the plain clash, said apart.
#[test]
fn a_remote_name_in_other_letter_case_finds_its_twin() {
    let facts = GitFacts;
    let taken = vec!["origin".to_string(), "mirror".to_string()];
    assert_eq!(facts.case_twin("Origin".into(), taken.clone()), "origin");
    assert_eq!(facts.case_twin("origin".into(), taken.clone()), "");
    assert_eq!(facts.case_twin("upstream".into(), taken), "");
}

/// What the tree's reading and the graph say beside the row reach the
/// menu's type: unmerged paths under a stopped merge grey a stash's apply
/// (`menu::State::conflicts`), and a first parent that is a merge greys a
/// squash as a fold into it (`menu::State::parent_merge`), and where a
/// shallow clone stops greys a rewrite reaching under it
/// (`menu::State::shallow`).
#[test]
fn a_menu_reads_the_trees_conflicts_and_the_commits_first_parent() {
    let why_in =
        |kind: &str, conflicts: i32, parent_parents: Option<u32>, shallow: Shallow, row: &str| {
            let merging = TreeStanding {
                op_text: "MERGING".into(),
                moves_blocked: true,
                ..(*tree()).clone()
            };
            let lead = RowLead {
                kind: kind.into(),
                full: if kind.is_empty() { "" } else { "stash@{0}" }.into(),
                ..RowLead::default()
            };
            let tree = if kind.is_empty() {
                (*tree()).clone()
            } else {
                merging
            };
            let menu = Ask {
                seen: "graph",
                tree: One::new(crate::encode::TreeReading {
                    standing: tree,
                    conflict_count: conflicts,
                    ..crate::encode::TreeReading::default()
                }),
                lead,
                commit: CommitStand {
                    history: Some(History::Straight),
                    parents: Some(1),
                    parent_parents,
                    shallow,
                    ..committed()
                },
                ..Ask::default()
            }
            .menu();
            why_of(&menu, row).map(str::to_string)
        };
    let why = |kind: &str, conflicts: i32, parent_parents: Option<u32>, row: &str| {
        why_in(kind, conflicts, parent_parents, Shallow::Whole, row)
    };
    assert_eq!(
        why("stash", 1, None, "apply-stash"),
        Some("conflicts-here".to_string())
    );
    assert_eq!(why("stash", 0, None, "apply-stash"), Some(String::new()));
    assert_eq!(
        why("", 0, Some(2), "squash"),
        Some("into-merge".to_string())
    );
    assert_eq!(why("", 0, Some(1), "squash"), Some(String::new()));
    assert_eq!(why("", 0, None, "squash"), Some(String::new()));
    assert_eq!(
        why_in("", 0, Some(1), Shallow::Edge, "drop"),
        Some("unfetched-base".to_string())
    );
    assert_eq!(
        why_in("", 0, Some(1), Shallow::OnEdge, "squash"),
        Some("unfetched-base".to_string())
    );
    assert_eq!(
        why_in("", 0, Some(1), Shallow::OnEdge, "drop"),
        Some(String::new())
    );
}

/// What the tab says a commit made here would be reaches the menu beside
/// what the graph says of the row's (`RepoTab.commitsHere`,
/// `GraphModel.commitStand`): a merge greys for an author git lacks where
/// it makes a commit — HEAD's branch not only moving forward, or the
/// settings making one all the same —, and a rebase, which keeps the
/// authors, for the committer alone.
#[test]
fn a_menu_reads_who_git_lacks_for_the_commit_a_press_makes() {
    use platitude_core::identity::Recordable;
    let why = |people: (bool, bool), forward: bool, merge_commits: bool, row: &str| {
        let (author, committer) = people;
        let menu = Ask {
            seen: "graph",
            commit: CommitStand {
                history: Some(History::Off),
                fast_forward: Some(forward),
                ..committed()
            },
            here: CommitsHere {
                people: Recordable { author, committer },
                merge_commits,
            },
            ..Ask::default()
        }
        .menu();
        why_of(&menu, row).map(str::to_string)
    };
    let no_author = (false, true);
    let greyed = Some("no-identity".to_string());
    let live = Some(String::new());
    assert_eq!(why(no_author, false, false, "merge"), greyed);
    assert_eq!(why(no_author, true, false, "merge"), live);
    assert_eq!(why(no_author, true, true, "merge"), greyed);
    assert_eq!(why(no_author, false, false, "rebase"), live);
    assert_eq!(why((true, false), false, false, "rebase"), greyed);
    assert_eq!(why((true, true), false, true, "merge"), live);
}

/// The commit box's commit records the committer alone where it keeps
/// another's author — an amend short of `--reset-author`, the commit ending
/// a stopped cherry-pick —, both elsewhere: a stopped rebase's or revert's
/// commit is one's own (`identity::Needs::of_commit`, measured on 2.55).
#[test]
fn the_commit_box_says_which_people_its_commit_records() {
    let needs = |amend, reset, op: &str| GitFacts.commit_needs(amend, reset, op.to_string());
    assert_eq!(needs(false, false, ""), "both");
    assert_eq!(needs(true, false, ""), "committer");
    assert_eq!(needs(true, true, ""), "both");
    assert_eq!(needs(false, false, "cherry-pick"), "committer");
    for op in ["rebase", "revert", "merge"] {
        assert_eq!(needs(false, false, op), "both", "{op}");
    }
}

/// The exit card's `--continue` makes the stopped step's commit of what is
/// staged: a rebase's and a cherry-pick's keep the stopped commit's author
/// and record the committer alone, a revert's are one's own
/// (`identity::Needs::of_continue`, measured on 2.55).
#[test]
fn the_exit_cards_continue_says_which_people_the_steps_commit_records() {
    let needs = |op: &str| GitFacts.continue_needs(op.to_string());
    assert_eq!(needs("rebase"), "committer");
    assert_eq!(needs("cherry-pick"), "committer");
    assert_eq!(needs("revert"), "both");
    assert_eq!(needs("merge"), "both");
}

/// A name of nothing but what git drops is refused, an empty one too; a
/// letter beside them is a name (`identity::IdentityValues::name_refused`).
#[test]
fn a_name_box_holding_only_what_git_drops_is_refused() {
    assert!(GitFacts.identity_name_refused(" ,; ".to_string()));
    assert!(GitFacts.identity_name_refused(String::new()));
    assert!(!GitFacts.identity_name_refused("Ada, Jr.".to_string()));
}
