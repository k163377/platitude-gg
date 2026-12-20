use super::*;
use platitude_core::session::{FollowUp, TreeWrite};

/// The two messages a settle puts on the tab's feed, by write.
fn told(feeds: &Feeds) -> Vec<(&'static str, u64)> {
    feeds
        .tab
        .drain()
        .iter()
        .filter_map(|message| match message {
            TabMsg::StatusUnread { id } => Some(("unread", *id)),
            TabMsg::WriteSettled { id } => Some(("settled", *id)),
            _ => None,
        })
        .collect()
}

/// A write whose status read behind it failed tells the tab so under its
/// id, and nothing more until it settles; another read failing tells
/// nothing. A settle is the settle alone, whatever walk it names.
#[test]
fn an_unseen_write_tells_a_failed_status_and_its_settle_comes_later() {
    // An id is the queue's to give: a write through the door of a
    // session nobody drives is accepted and never starts.
    let tab = testkit::installed_tab();
    testkit::open_installed_tab(tab);
    let id = from_session(tab, |s| {
        s.submit(TreeWrite::StagePaths {
            paths: vec!["a.txt".to_string()],
        })
        .map(|asked| asked.id)
    })
    .flatten()
    .expect("accepted");
    let feeds = Arc::new(Feeds::default());
    let sink = BridgeSink::new(Arc::clone(&feeds), 1, Arc::default());
    let unseen = |failed| SessionEvent::WriteUnseen { id, failed };

    sink.event(unseen(vec![FollowUp::Worktrees]));
    assert_eq!(told(&feeds), []);
    sink.event(unseen(vec![FollowUp::Worktrees, FollowUp::Status]));
    assert_eq!(told(&feeds), [("unread", id.as_u64())]);
    sink.event(SessionEvent::WriteSettled {
        id,
        kind: OperationKind::Stage,
        failed: vec![FollowUp::Graph],
    });
    assert_eq!(told(&feeds), [("settled", id.as_u64())]);
}

/// A landed merge of a row whose ref stands elsewhere since goes to the
/// tab in the page's words: the ref's kind as its chip is marked, and
/// the row's commit as the graph shortens it.
#[test]
fn a_moved_row_reaches_the_tab_in_the_pages_words() {
    let feeds = Arc::new(Feeds::default());
    let sink = BridgeSink::new(Arc::clone(&feeds), 1, Arc::default());
    let row = platitude_core::Oid::from_hex_str("0123456789abcdef0123456789abcdef01234567")
        .expect("an object id");

    sink.event(SessionEvent::RowRefMoved {
        rebase: true,
        space: platitude_core::refs::RefNamespace::RemoteBranch,
        name: "origin/main".to_string(),
        row,
    });

    let told: Vec<(bool, String, String, String)> = feeds
        .tab
        .drain()
        .into_iter()
        .filter_map(|message| match message {
            TabMsg::RowRefMoved(moved) => Some((moved.rebase, moved.space, moved.name, moved.row)),
            _ => None,
        })
        .collect();
    assert_eq!(
        told,
        [(
            true,
            "remote".to_string(),
            "origin/main".to_string(),
            "01234567".to_string()
        )]
    );
}

/// git's answer to an asked write is noted for the tab's writes out
/// whatever became of the page: retired, the sink drops the answer and
/// wakes the page to take the write of the session that went off the
/// list (`ops::Outs::prune_closed`). An unasked fetch's is not noted.
#[test]
fn an_answer_is_noted_after_the_sink_is_retired() {
    let tab = testkit::installed_tab();
    testkit::open_installed_tab(tab);
    let id = from_session(tab, |s| {
        s.submit(TreeWrite::StagePaths {
            paths: vec!["a.txt".to_string()],
        })
        .map(|asked| asked.id)
    })
    .flatten()
    .expect("accepted");
    let feeds = Arc::new(Feeds::default());
    let finished = Arc::new(crate::ops::Finished::default());
    let sink = BridgeSink::new(Arc::clone(&feeds), 1, Arc::clone(&finished));
    let answer = |kind| SessionEvent::WriteFinished {
        own_words: None,
        id,
        kind,
        error: None,
        report: None,
        head_seq: 0,
        reads_from: 0,
    };
    let woken = || {
        feeds
            .tab
            .drain()
            .iter()
            .filter(|message| matches!(message, TabMsg::OutsMoved))
            .count()
    };
    sink.retire_reads();
    sink.event(answer(OperationKind::Push));
    assert!(finished.has(id.as_u64()));
    assert_eq!(woken(), 1, "a page standing elsewhere is woken");
    sink.retire();
    sink.event(answer(OperationKind::AutoFetch));
    assert_eq!(woken(), 0, "nobody asked for it");
    sink.event(answer(OperationKind::Push));
    assert_eq!(woken(), 1, "the page is woken, the answer itself dropped");
}

/// A write the page left standing elsewhere that git turned down is
/// told to it as a refusal nobody there pressed for, with its report or
/// without (`RepoTab::left_answered`); a landing says nothing, and a closed
/// tab's refusal goes nowhere. A session opening over the page keeps the word
/// (`Feeds::clear_queued_reads`) — git's refusal told the page as its
/// own and not drained yet too, as nobody's; a landing goes.
#[test]
fn a_refusal_of_a_session_the_page_left_is_told_to_it() {
    let tab = testkit::installed_tab();
    testkit::open_installed_tab(tab);
    let id = from_session(tab, |s| {
        s.submit(TreeWrite::StagePaths {
            paths: vec!["a.txt".to_string()],
        })
        .map(|asked| asked.id)
    })
    .flatten()
    .expect("accepted");
    let feeds = Arc::new(Feeds::default());
    let sink = BridgeSink::new(Arc::clone(&feeds), 1, Arc::default());
    let answer = |error: Option<&str>, report| SessionEvent::WriteFinished {
        own_words: None,
        id,
        kind: OperationKind::Push,
        error: error.map(str::to_string),
        report,
        head_seq: 0,
        reads_from: 0,
    };
    let told = || {
        feeds
            .tab
            .drain()
            .into_iter()
            .filter_map(|message| match message {
                TabMsg::LeftAnswered { error, report, .. } if error.is_empty() => {
                    assert!(report.is_none());
                    Some("landed")
                }
                TabMsg::LeftAnswered { report, .. } => {
                    Some(report.map_or("refused", |_| "reported"))
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    sink.retire_reads();
    let hook = platitude_core::WriteReport::on_remote(
        platitude_core::ReportKind::PrePush,
        "origin",
        "main",
    );
    sink.event(answer(Some("hook said no"), Some(hook)));
    assert_eq!(told(), ["reported"]);
    sink.event(answer(Some("unreachable"), None));
    assert_eq!(told(), ["refused"]);
    sink.event(answer(Some("unreachable"), None));
    feeds.clear_queued_reads();
    assert_eq!(told(), ["refused"], "kept as the next session opens");
    let carried = BridgeSink::new(Arc::clone(&feeds), 2, Arc::default());
    carried.event(answer(Some("unreachable"), None));
    carried.event(answer(None, None));
    feeds.clear_queued_reads();
    assert_eq!(
        told(),
        ["refused", "landed"],
        "told as its own, then left: the left session's, a push's landing among them"
    );
    sink.event(answer(None, None));
    assert_eq!(
        told(),
        ["landed"],
        "a push's landing, for its press here to put its mark down"
    );
    sink.retire();
    sink.event(answer(Some("unreachable"), None));
    feeds.clear_queued_reads();
    assert_eq!(
        told(),
        ["refused"],
        "a tab gone from the front hears it as it comes back"
    );
    sink.close();
    sink.event(answer(Some("unreachable"), None));
    assert!(told().is_empty(), "a closed tab hears nothing");
}

/// A commit of a session the page left is told landed too, for the words its
/// worktree's draft holds to go (`Hub::commit_landed`) — told the page as its
/// own and not drained yet as well; another write's landing is told nobody.
#[test]
fn a_commit_landing_of_a_session_the_page_left_is_told_to_it() {
    let tab = testkit::installed_tab();
    testkit::open_installed_tab(tab);
    let id = from_session(tab, |s| {
        s.submit(TreeWrite::StagePaths {
            paths: vec!["a.txt".to_string()],
        })
        .map(|asked| asked.id)
    })
    .flatten()
    .expect("accepted");
    let feeds = Arc::new(Feeds::default());
    let sink = BridgeSink::new(Arc::clone(&feeds), 1, Arc::default());
    let landed = |kind| SessionEvent::WriteFinished {
        own_words: None,
        id,
        kind,
        error: None,
        report: None,
        head_seq: 0,
        reads_from: 0,
    };
    let told = || {
        let words = feeds.tab.drain().into_iter();
        words
            .filter_map(|message| match message {
                TabMsg::LeftAnswered { kind, error, .. } if error.is_empty() => Some(kind),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    for kind in [OperationKind::Commit, OperationKind::Stash] {
        sink.event(landed(kind));
    }
    feeds.clear_queued_reads();
    assert_eq!(told(), [OperationKind::Commit], "queued as the page's own");
    sink.retire_reads();
    for kind in [OperationKind::Commit, OperationKind::Stash] {
        sink.event(landed(kind));
    }
    assert_eq!(told(), [OperationKind::Commit], "answered since");
}

/// A session opening over the page empties what the last one queued
/// and tells the page, last, to read its writes out again
/// (`Feeds::clear_queued_reads`): the word that one of them was answered
/// may be among what went.
#[test]
fn a_session_opening_tells_the_page_to_read_its_writes_out_again() {
    let feeds = Feeds::default();
    feeds.tab.push(TabMsg::WriteSettled { id: 1 });
    feeds.tab.push(TabMsg::OutsMoved);
    feeds.tab.push(TabMsg::WriteSettled { id: 2 });
    feeds.clear_queued_reads();
    let left = feeds.tab.drain();
    assert!(matches!(left.as_slice(), [TabMsg::OutsMoved]), "{left:?}");
}

/// The standing session's read for a write of one that went reaches the
/// tab under that write's id: what lets the Commit button and the diff's
/// marks go (`RepoTab::read_for_heard`).
#[test]
fn a_read_for_a_gone_sessions_write_reaches_the_tab() {
    let tab = testkit::installed_tab();
    testkit::open_installed_tab(tab);
    let id = from_session(tab, |s| {
        s.submit(TreeWrite::StagePaths {
            paths: vec!["a.txt".to_string()],
        })
        .map(|asked| asked.id)
    })
    .flatten()
    .expect("accepted");
    let feeds = Arc::new(Feeds::default());
    let sink = BridgeSink::new(Arc::clone(&feeds), 1, Arc::default());
    sink.event(SessionEvent::ReadFor { id });
    let told = feeds.tab.drain();
    assert!(
        matches!(told.as_slice(), [TabMsg::ReadFor { id: read }] if *read == id.as_u64()),
        "{told:?}"
    );
}

/// A fetch nobody asked for reaches the tab off the write state's
/// surface, its start and its answer under the id its settle comes
/// under: the toolbar's ring turns between the first and the last
/// (`RepoTab::unshown`).
#[test]
fn an_unasked_fetch_is_told_under_the_id_its_settle_comes_under() {
    let tab = testkit::installed_tab();
    testkit::open_installed_tab(tab);
    let id = from_session(tab, |s| {
        s.submit(TreeWrite::StagePaths {
            paths: vec!["a.txt".to_string()],
        })
        .map(|asked| asked.id)
    })
    .flatten()
    .expect("accepted");
    let feeds = Arc::new(Feeds::default());
    let sink = BridgeSink::new(Arc::clone(&feeds), 1, Arc::default());
    for kind in [OperationKind::AutoFetch, OperationKind::OpenFetch] {
        sink.event(SessionEvent::WriteStarted {
            id,
            kind,
            footprint: platitude_core::footprint::Footprint::everything(),
        });
        sink.event(SessionEvent::WriteFinished {
            own_words: None,
            id,
            kind,
            error: None,
            report: None,
            head_seq: 0,
            reads_from: 0,
        });
        sink.event(SessionEvent::WriteSettled {
            id,
            kind,
            failed: Vec::new(),
        });
        let told: Vec<_> = feeds
            .tab
            .drain()
            .iter()
            .map(|message| match message {
                TabMsg::AutoFetch {
                    id,
                    kind,
                    running: true,
                    ..
                } => ("started", *id, Some(*kind)),
                TabMsg::AutoFetch {
                    id,
                    kind,
                    running: false,
                    ..
                } => ("answered", *id, Some(*kind)),
                TabMsg::WriteSettled { id } => ("settled", *id, None),
                other => panic!("an unasked fetch told as {other:?}"),
            })
            .collect();
        assert_eq!(
            told,
            [
                ("started", id.as_u64(), Some(kind)),
                ("answered", id.as_u64(), Some(kind)),
                ("settled", id.as_u64(), None),
            ]
        );
    }
}

/// A status reaches its four readers — the three bucket lists and the
/// worktree's counts — as the allocation the session sent: copied for
/// each, every read would copy a list as long as the tree is dirty four
/// times over.
#[test]
fn a_status_reaches_every_reader_as_the_allocation_the_session_sent() {
    let feeds = Arc::new(Feeds::default());
    let sink = BridgeSink::new(Arc::clone(&feeds), 1, Arc::default());
    let status = Arc::new(WorktreeStatus {
        items: vec![platitude_core::status::StatusItem::Untracked {
            path: "new.txt".to_string(),
        }],
        ..WorktreeStatus::default()
    });
    sink.event(SessionEvent::StatusLoaded {
        status: Arc::clone(&status),
        head_seq: 1,
        looked: 1,
        op_state: OpState::default(),
        progress: None,
        sides: platitude_core::conflict::Sides::default(),
        op_message: String::new(),
        op_commits: String::new(),
        merge_tool: String::new(),
        push: None,
        eol_marks: Arc::default(),
        lfs_needed: 0,
        not_copied: Arc::default(),
        lfs_stuck: Arc::default(),
        stop: platitude_core::integrate::RebaseStop::default(),
    });

    for list in [
        &feeds.status_nav_conflicts,
        &feeds.status_nav_unstaged,
        &feeds.status_nav_staged,
    ] {
        let told = list.drain().pop().expect("the list was told the status");
        assert!(Arc::ptr_eq(&told.status, &status));
    }
    let counts = feeds.status.drain().pop();
    let Some(StateMsg::Status(told)) = counts else {
        panic!("the worktree's counts were told the status");
    };
    assert!(Arc::ptr_eq(&told.status, &status));
    assert_eq!(
        own_status_bytes(&status),
        0,
        "and no reader of a shared one weighs it as its own"
    );
}

/// Who a commit is by reaches the tab as git answered it
/// (`AuthorConfig::recorded`), whatever `user.*` holds: the people git
/// records off something else, and none where it records none.
#[test]
fn who_a_commit_is_by_reaches_the_tab_as_git_answered() {
    use platitude_core::identity::{AuthorConfig, Identity, Recorded};
    let feeds = Arc::new(Feeds::default());
    let sink = BridgeSink::new(Arc::clone(&feeds), 1, Arc::default());
    let person = |name: &str| Identity {
        name: Some(name.to_string()),
        email: Some(format!("{name}@example.com")),
    };
    let committer_alone = Recorded {
        author: None,
        committer: Some(person("committer")),
    };
    for (identity, recorded) in [
        (Identity::default(), Recorded::default()),
        (person("user"), committer_alone),
    ] {
        sink.event(SessionEvent::AuthorLoaded {
            config: AuthorConfig {
                identity,
                recorded: recorded.clone(),
                ..AuthorConfig::default()
            },
        });
        let told = feeds.tab.drain();
        assert!(
            matches!(told.as_slice(), [TabMsg::Author { recorded: said, .. }] if *said == recorded),
            "{told:?}"
        );
    }
}
