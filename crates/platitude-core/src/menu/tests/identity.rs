//! Which of a commit's two people a row's press has git record
//! (`identity::Needs`), and when a merge takes them where it could
//! fast-forward (`identity::MergeFf`). With neither, `lines` holds the rows
//! that make a commit greying.

use super::testkit::*;
use crate::identity::Recordable;
use crate::menu::{History, Row, Subject, Why};

/// With a committer and no author, only the rows whose commit is the
/// identity's own grey — a revert, a merge commit, a rewrite whose range
/// starts at the first commit (`--root`) —; what replays or picks a commit
/// keeps its author and goes (`identity::Needs`, measured on 2.55).
#[test]
fn with_a_committer_and_no_author_only_the_commits_of_ones_own_grey() {
    let tree = on_main();
    let graph = |history, fast_forward, parents, parent_parents| {
        said(&on_graph(Subject {
            history,
            fast_forward,
            parents,
            parent_parents,
            identity: Recordable {
                author: false,
                committer: true,
            },
            ..row(None, "", &tree)
        }))
    };
    let apart = graph(Some(History::Off), Some(false), Some(1), Some(1));
    assert_eq!(at(&apart, Row::CherryPick), LIVE);
    assert_eq!(at(&apart, Row::Rebase), LIVE);
    assert_eq!(at(&apart, Row::Revert), greyed(Why::NoIdentity));
    assert_eq!(at(&apart, Row::Merge), greyed(Why::NoIdentity));
    let mine = graph(Some(History::Straight), Some(false), Some(1), Some(1));
    assert_eq!(at(&mine, Row::Squash), LIVE);
    assert_eq!(at(&mine, Row::Drop), LIVE);
    // The range runs from the first commit: `--root` lays a root commit of
    // the identity's own.
    let over_root = graph(Some(History::Straight), Some(false), Some(1), Some(0));
    assert_eq!(at(&over_root, Row::Squash), greyed(Why::NoIdentity));
    assert_eq!(at(&over_root, Row::Drop), LIVE);
    let root = graph(Some(History::Straight), Some(false), Some(0), None);
    assert_eq!(at(&root, Row::Drop), greyed(Why::NoIdentity));
    // No committer: every row that writes a commit greys.
    let none = said(&on_graph(Subject {
        history: Some(History::Straight),
        fast_forward: Some(false),
        parents: Some(1),
        parent_parents: Some(1),
        identity: Recordable {
            author: true,
            committer: false,
        },
        ..row(None, "", &tree)
    }));
    for pressed in [Row::Squash, Row::Drop, Row::Revert] {
        assert_eq!(at(&none, pressed), greyed(Why::NoIdentity), "{pressed:?}");
    }
}

/// Where `merge.ff` or the branch's `mergeOptions` say not to fast-forward,
/// a merge that could only move the branch forward makes a merge commit,
/// which takes the identity; a rebase there still only moves it forward.
#[test]
fn a_merge_set_never_to_fast_forward_takes_the_identity() {
    let tree = on_main();
    let graph = |fast_forward, merge_commits| {
        said(&on_graph(Subject {
            history: Some(History::Off),
            fast_forward,
            parents: Some(1),
            identity: Recordable::default(),
            merge_commits,
            ..row(None, "", &tree)
        }))
    };
    let ahead = graph(Some(true), true);
    assert_eq!(at(&ahead, Row::Merge), greyed(Why::NoIdentity));
    assert_eq!(at(&ahead, Row::Rebase), LIVE);
    assert_eq!(
        at(&graph(None, true), Row::Merge),
        greyed(Why::NoIdentity),
        "every merge there makes a commit"
    );
    assert_eq!(at(&graph(Some(true), false), Row::Merge), LIVE);
}

/// With both people there, no row reads whether the commit only moves
/// HEAD's branch forward (`Reading::no_identity_unless_forward`): every
/// menu says the same whatever the window answered — what lets a menu stand
/// without walking the graph's commits for it (`GraphModel.commitStand`).
#[test]
fn with_both_people_no_row_reads_whether_the_commit_fast_forwards() {
    let tree = on_main();
    let histories = [
        None,
        Some(History::Off),
        Some(History::Straight),
        Some(History::PastMerge),
    ];
    for history in histories {
        for merge_commits in [false, true] {
            for graph in [false, true] {
                let menu = |fast_forward| {
                    let listed = Subject {
                        history,
                        fast_forward,
                        parents: Some(1),
                        identity: Recordable {
                            author: true,
                            committer: true,
                        },
                        merge_commits,
                        ..row(BRANCH, "topic", &tree)
                    };
                    said(&if graph { on_graph(listed) } else { listed })
                };
                let unread = menu(None);
                for answered in [Some(true), Some(false)] {
                    assert_eq!(
                        menu(answered),
                        unread,
                        "{history:?} merge_commits={merge_commits} graph={graph} {answered:?}"
                    );
                }
            }
        }
    }
}
