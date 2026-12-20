//! What a write leaves to be read for the page once git has answered it
//! (`session::page_reads`): made on a page that stays, ahead of the write's
//! answer, and not at all for one that has been left — its session closed,
//! or the writes given up on in the wait to leave.
//!
//! Each write here is run on a page that stays and on ones left, over
//! repositories made alike, and what the session ran after the command that
//! did the write is set side by side: on the page that stayed, its own steps
//! and the reads for the page; on one left, its own steps and nothing else.
//! The page is left from inside the sink call that says that command starts,
//! so git answers behind it.

use std::sync::Arc;

use crate::support::remote::{far_tag, origin_and_clone};
use crate::support::session::{
    CaptureSink, command_words, opened, quiet, write_answer, write_settled,
};
use crate::support::wait::bounded;
use crate::support::{TestRepo, barrier_hook, oid, seen};
use platitude_core::branch::{CheckoutTarget, ResetMode};
use platitude_core::commit::CommitOptions;
use platitude_core::integrate::{MergeOptions, Pressed, RebaseOptions};
use platitude_core::process::CommandEnd;
use platitude_core::session::{
    FarTagWrite, HistoryWrite, MoveSeen, NameWrite, Recording, RemoteWrite, RepoSession,
    SessionEvent, TreeWrite, Write,
};
use platitude_core::{OperationId, remote};

/// A write that leaves something to be read for the page.
struct Owing {
    /// The repository the write is asked in — behind it the one it reaches,
    /// kept for as long — and the write.
    made: fn() -> (TestRepo, Option<TestRepo>, Ask),
    /// How the command that does the write begins, after `git`: the last of
    /// the write's commands that does.
    does_it: &'static str,
    /// How each read for the page begins, in their order; none where they
    /// run outside the write's rows.
    reads: &'static [&'static str],
    /// What the page is told out of them; `None` for what the listing behind
    /// the write draws.
    tells: Option<fn(&SessionEvent) -> bool>,
    /// Whether a give-up lets git finish it: a local write.
    local: bool,
}

/// The write as the screen would ask it of an open session.
type Ask = Box<dyn FnOnce(&Arc<RepoSession>) -> Write>;

/// How the page stands as git answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Stays,
    Closed,
    GivenUpOn,
}

const LEFT_BEHIND: &str = "rev-list -1";
/// The line a rewrite took beside the one it left.
const BOTH_LINES: &str = "log -z '--format=%H%x00%P%x00";
const ROWS_REF: &str = "for-each-ref '--format=%(refname)%00";

fn took_away(event: &SessionEvent) -> bool {
    matches!(event, SessionEvent::DiscardsChanged { restored } if restored.is_empty())
}

fn row_moved(event: &SessionEvent) -> bool {
    matches!(event, SessionEvent::RowRefMoved { .. })
}

/// `main` two commits on from `root`.
fn two_on() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "root\n", "root");
    repo.commit_file("b.txt", "b\n", "main one");
    repo.commit_file("c.txt", "c\n", "main two");
    repo
}

/// `main` and `aside` parted at `root`, `aside` moved on since its row was
/// pressed: the repository and the row.
fn a_row_that_moved() -> (TestRepo, Pressed) {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "root\n", "root");
    repo.git(&["switch", "-q", "-c", "aside"]);
    let shown = oid(&repo.commit_file_id("aside.txt", "aside\n", "aside"));
    repo.commit_file("later.txt", "later\n", "aside, later");
    repo.git(&["switch", "-q", "main"]);
    repo.commit_file("b.txt", "b\n", "main one");
    let on = Pressed {
        oid: shown,
        name: Some("refs/heads/aside".into()),
    };
    (repo, on)
}

/// `other` off `root` with a commit the question never showed, agreed to be
/// moved onto a commit `main` has left since: every read a move leaves.
fn a_move_that_says_it_all() -> (TestRepo, MoveSeen) {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "root\n", "root");
    repo.git(&["switch", "-q", "-c", "other"]);
    let tip = oid(&repo.commit_file_id("other.txt", "other\n", "other"));
    repo.commit_file("unseen.txt", "unseen\n", "written since");
    repo.git(&["switch", "-q", "main"]);
    let onto = oid(&repo.commit_file_id("b.txt", "b\n", "main one"));
    repo.commit_file("c.txt", "c\n", "main two");
    (repo, MoveSeen { tip, onto })
}

fn amend(session: &Arc<RepoSession>, message: &str) -> Write {
    TreeWrite::Commit {
        message: message.into(),
        options: CommitOptions {
            amend: true,
            ..Default::default()
        },
        head: seen::head(session),
        stop: platitude_core::integrate::StopSeen::default(),
    }
    .into()
}

/// A clone with a tag `v1` the remote has not got.
fn a_tag_to_send() -> (TestRepo, TestRepo) {
    let (bare, mut work) = origin_and_clone();
    work.git(&["tag", "v1"]);
    (bare, work)
}

/// One run of a write: what followed the command that did it.
struct Ran {
    /// The write's own commands behind it, object names left out.
    own: Vec<String>,
    /// Everything else the session ran behind it.
    beside: Vec<String>,
    /// How many times the page was told, and whether ahead of the answer.
    told: usize,
    told_first: bool,
}

/// A command's words with the object names taken out, which differ from one
/// repository to the next.
fn words(display: &str) -> String {
    let is_name = |word: &str| word.len() == 40 && word.bytes().all(|b| b.is_ascii_hexdigit());
    command_words(display)
        .split(' ')
        .map(|word| if is_name(word) { "<oid>" } else { word })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Runs `run` inside the sink call that says a command beginning `line`
/// starts for a write: ahead of its spawn.
fn as_it_starts(sink: &CaptureSink, line: &'static str, run: impl FnOnce() + Send + 'static) {
    sink.hook_once(
        move |e| {
            matches!(e, SessionEvent::CommandStarted { display, operation: Some(_), .. }
                if command_words(display).starts_with(line))
        },
        run,
    );
}

async fn ran(case: &Owing, page: Page) -> Ran {
    let (repo, far, ask) = (case.made)();
    let (sink, session) = opened(&repo).await;
    quiet(&sink, &session).await;
    session.set_recording(Recording::WithBackground);
    let from = sink.events.lock().unwrap().len();
    let write = ask(&session);
    let leaving = Arc::clone(&session);
    as_it_starts(&sink, case.does_it, move || match page {
        Page::Stays => {}
        Page::Closed => leaving.close(),
        Page::GivenUpOn => leaving.abandon_asked_writes(),
    });
    let id = session.submit(write).expect("accepted").id;
    assert_eq!(write_answer(&sink, id).await, None, "{page:?}");
    assert_eq!(write_settled(&sink, id).await, [], "{page:?}");
    session.close_and_wait().await;
    drop(far);

    let events = sink.events.lock().unwrap();
    let events = &events[from..];
    let answer = events
        .iter()
        .position(|e| matches!(e, SessionEvent::WriteFinished { id: got, .. } if *got == id))
        .expect("answered above");
    let started = |e: &SessionEvent| match e {
        SessionEvent::CommandStarted {
            display, operation, ..
        } => Some((*operation == Some(id), words(display))),
        _ => None,
    };
    let does_it = events
        .iter()
        .rposition(|e| {
            started(e).is_some_and(|(own, words)| own && words.starts_with(case.does_it))
        })
        .unwrap_or_else(|| panic!("no `{}` ran", case.does_it));
    let (own, beside): (Vec<_>, Vec<_>) = events[does_it + 1..]
        .iter()
        .filter_map(started)
        .partition(|(own, _)| *own);
    let told: Vec<usize> = events
        .iter()
        .enumerate()
        .filter(|(_, e)| case.tells.is_some_and(|tells| tells(e)))
        .map(|(at, _)| at)
        .collect();
    Ran {
        own: own.into_iter().map(|(_, words)| words).collect(),
        beside: beside.into_iter().map(|(_, words)| words).collect(),
        told: told.len(),
        told_first: told.iter().all(|at| *at < answer),
    }
}

/// Takes the reads beginning as `reads` out of `own`, in their order;
/// answers what is left.
fn less(own: &[String], reads: &[&str]) -> Vec<String> {
    let mut due = reads.iter().peekable();
    let left = own
        .iter()
        .filter(|words| due.next_if(|read| words.starts_with(**read)).is_none())
        .cloned()
        .collect();
    assert_eq!(due.next(), None, "read for the page, of {own:#?}");
    left
}

/// On a page that stays, the write makes its reads for the page ahead of its
/// answer, and tells what it found. On a page left as git runs — closed, or
/// its writes given up on — it goes through the steps of its own it went
/// through there, and nothing is read: for the page, or behind the answer.
///
/// Its test declares `worker_threads = 2`: the hook parks a worker
/// (`CaptureSink::hook_once`).
async fn read_for_its_page_alone(case: Owing) {
    let stayed = ran(&case, Page::Stays).await;
    let steps = less(&stayed.own, case.reads);
    assert!(
        case.tells.is_none() || stayed.told > 0,
        "the page that stayed is told"
    );
    assert!(stayed.told_first, "ahead of the answer");

    let given_up = case.local.then_some(Page::GivenUpOn);
    for page in [Page::Closed].into_iter().chain(given_up) {
        let left = ran(&case, page).await;
        assert_eq!(left.own, steps, "{page:?}: its own steps alone");
        assert_eq!(left.beside, [""; 0], "{page:?}: nothing beside them");
        assert_eq!(left.told, 0, "{page:?}: nothing is told");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_is_read_once_left_behind_an_amend() {
    read_for_its_page_alone(Owing {
        made: || {
            (
                two_on(),
                None,
                Box::new(|session| amend(session, "amended")),
            )
        },
        does_it: "commit ",
        reads: &[LEFT_BEHIND],
        tells: Some(took_away),
        local: true,
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_is_read_once_left_behind_a_reset() {
    read_for_its_page_alone(Owing {
        made: || {
            let mut repo = two_on();
            let at = oid(&repo.git(&["rev-parse", "HEAD~1"]));
            let ask = move |session: &Arc<RepoSession>| {
                TreeWrite::Reset {
                    at,
                    mode: ResetMode::Mixed,
                    head: seen::head(session),
                }
                .into()
            };
            (repo, None, Box::new(ask))
        },
        does_it: "reset ",
        reads: &[LEFT_BEHIND],
        tells: Some(took_away),
        local: true,
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_is_read_once_left_behind_a_switch_off_a_detached_heads_own_commit() {
    read_for_its_page_alone(Owing {
        made: || {
            let mut repo = two_on();
            repo.git(&["switch", "-q", "--detach"]);
            repo.commit_file("loose.txt", "loose\n", "on no branch");
            let target = CheckoutTarget::Branch {
                name: "main".into(),
            };
            let ask = move |_: &Arc<RepoSession>| TreeWrite::Checkout { target }.into();
            (repo, None, Box::new(ask))
        },
        does_it: "switch ",
        reads: &[LEFT_BEHIND],
        tells: Some(took_away),
        local: true,
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_is_read_once_left_behind_a_move_of_a_branch() {
    read_for_its_page_alone(Owing {
        made: || {
            let (repo, agreed) = a_move_that_says_it_all();
            let ask = move |_: &Arc<RepoSession>| {
                TreeWrite::CheckoutMovingBranch {
                    local: "other".into(),
                    start: "main".into(),
                    leaving: None,
                    agreed: Some(agreed),
                }
                .into()
            };
            (repo, None, Box::new(ask))
        },
        does_it: "switch ",
        reads: &[
            LEFT_BEHIND,
            "log --walk-reflogs",
            "rev-list --count",
            "rev-parse ",
            "rev-parse ",
            "rev-list --count",
        ],
        tells: Some(|e| matches!(e, SessionEvent::MoveNeedsAsk { follow: true, .. })),
        local: true,
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_is_read_once_left_behind_a_merge_of_a_row_whose_branch_moved() {
    read_for_its_page_alone(Owing {
        made: || {
            let (repo, on) = a_row_that_moved();
            let ask = move |session: &Arc<RepoSession>| {
                HistoryWrite::Merge {
                    on,
                    options: MergeOptions::default(),
                    head: seen::head(session),
                }
                .into()
            };
            (repo, None, Box::new(ask))
        },
        does_it: "merge ",
        reads: &[ROWS_REF, "rev-list --no-walk"],
        tells: Some(row_moved),
        local: true,
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_is_read_once_left_behind_a_rebase_onto_a_row_whose_branch_moved() {
    read_for_its_page_alone(Owing {
        made: || {
            let (repo, onto) = a_row_that_moved();
            let ask = move |session: &Arc<RepoSession>| {
                HistoryWrite::Rebase {
                    onto,
                    options: RebaseOptions::default(),
                    head: seen::head(session),
                }
                .into()
            };
            (repo, None, Box::new(ask))
        },
        does_it: "rebase ",
        reads: &[LEFT_BEHIND, BOTH_LINES, ROWS_REF],
        tells: Some(row_moved),
        local: true,
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_is_read_once_left_behind_a_branch_git_would_not_set_to_track() {
    read_for_its_page_alone(Owing {
        made: || {
            let mut repo = two_on();
            repo.git(&["update-ref", "refs/remotes/gone/main", "HEAD~1"]);
            let target = CheckoutTarget::Create {
                local: "made".into(),
                at: oid(&repo.git(&["rev-parse", "HEAD~1"])),
                reading: remote::TrackingRef::listed("gone/main"),
            };
            let ask = move |_: &Arc<RepoSession>| TreeWrite::Checkout { target }.into();
            (repo, None, Box::new(ask))
        },
        does_it: "branch --set-upstream-to",
        reads: &[],
        tells: Some(|e| matches!(e, SessionEvent::NotTracking { .. })),
        local: true,
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_is_read_once_left_behind_a_tag_sent() {
    read_for_its_page_alone(Owing {
        made: || {
            let (bare, work) = a_tag_to_send();
            let ask = |_: &Arc<RepoSession>| {
                FarTagWrite::Push {
                    target: far_tag("origin", "v1"),
                    expect: None,
                }
                .into()
            };
            (work, Some(bare), Box::new(ask))
        },
        does_it: "push ",
        reads: &["ls-remote --tags -- origin"],
        tells: None,
        local: false,
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_is_read_once_left_behind_a_fetch() {
    read_for_its_page_alone(Owing {
        made: || {
            let (bare, work) = origin_and_clone();
            let ask = |_: &Arc<RepoSession>| RemoteWrite::Fetch { remote: None }.into();
            (work, Some(bare), Box::new(ask))
        },
        does_it: "fetch ",
        reads: &["ls-remote --tags -- origin"],
        tells: None,
        local: false,
    })
    .await;
}

/// What a write is about to move off is read ahead of git for the page
/// alone, so a write still queued as its page is left reads none of it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_write_queued_as_its_page_is_left_reads_nothing_for_it_ahead_of_git() {
    let ahead_of_git = async |leave: bool| {
        let mut repo = two_on();
        repo.git(&["switch", "-q", "--detach"]);
        repo.commit_file("loose.txt", "loose\n", "on no branch");
        let (sink, session) = opened(&repo).await;
        quiet(&sink, &session).await;
        let closing = Arc::clone(&session);
        as_it_starts(&sink, "branch ", move || {
            if leave {
                closing.close();
            }
        });
        session
            .submit(NameWrite::CreateBranch {
                name: "in-front".into(),
                start_point: None,
                switch_to: false,
            })
            .expect("accepted");
        let queued = session
            .submit(TreeWrite::Checkout {
                target: CheckoutTarget::Branch {
                    name: "main".into(),
                },
            })
            .expect("accepted")
            .id;
        assert_eq!(write_answer(&sink, queued).await, None);
        let commands = commands_of(&sink, queued);
        session.close_and_wait().await;
        commands
    };
    let stayed = ahead_of_git(false).await;
    let left = ahead_of_git(true).await;
    assert!(
        left.len() == 1 && left[0].starts_with("switch "),
        "the switch alone: {left:#?}"
    );
    assert!(
        stayed.iter().any(|words| words.starts_with(LEFT_BEHIND)),
        "on a page that stays it says what it left: {stayed:#?}"
    );
}

/// The commands run under the write `id`, object names left out.
fn commands_of(sink: &CaptureSink, id: OperationId) -> Vec<String> {
    sink.events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|e| match e {
            SessionEvent::CommandStarted {
                display,
                operation: Some(got),
                ..
            } if *got == id => Some(words(display)),
            _ => None,
        })
        .collect()
}

/// A read for the page under way as the page is left is stopped with it, and
/// the write it stands behind answers as landed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_read_under_way_ends_with_its_page() {
    let repo = two_on();
    let (sink, session) = opened(&repo).await;
    quiet(&sink, &session).await;
    let closing = Arc::clone(&session);
    as_it_starts(&sink, LEFT_BEHIND, move || closing.close());
    let id = session
        .submit(amend(&session, "amended"))
        .expect("accepted")
        .id;
    assert_eq!(write_answer(&sink, id).await, None, "the amend landed");
    {
        let events = sink.events.lock().unwrap();
        let read = events
            .iter()
            .find_map(|e| match e {
                SessionEvent::CommandStarted { id, display, .. }
                    if command_words(display).starts_with(LEFT_BEHIND) =>
                {
                    Some(*id)
                }
                _ => None,
            })
            .expect("the read was asked for");
        assert!(
            events.iter().any(|e| matches!(
                e,
                SessionEvent::CommandFinished { id, end: CommandEnd::Cancelled, .. } if *id == read
            )),
            "and stopped"
        );
        assert!(!events.iter().any(took_away), "nothing is told of it");
    }
    session.close_and_wait().await;
}

/// A give-up reaches the writes asked so far. One asked after it — the page
/// stayed after all — leaves its reads for the page and is read behind, the
/// way it would have been.
#[tokio::test(flavor = "multi_thread")]
async fn a_write_asked_after_a_give_up_is_read_for_again() {
    let repo = two_on();
    let release = repo.path.join(".git").join("hook-release");
    repo.write_hook("pre-commit", &barrier_hook(&release));
    let (sink, session) = opened(&repo).await;
    quiet(&sink, &session).await;

    let given_up = session
        .submit(amend(&session, "amended"))
        .expect("accepted")
        .id;
    sink.wait_for("the amend started", |evs| {
        evs.iter()
            .any(|e| matches!(e, SessionEvent::WriteStarted { id, .. } if *id == given_up))
            .then_some(())
    })
    .await;
    session.abandon_asked_writes();
    std::fs::write(&release, b"go").expect("release the hook");
    assert_eq!(write_answer(&sink, given_up).await, None, "it landed");
    assert_eq!(write_settled(&sink, given_up).await, []);
    assert_eq!(sink.count(took_away), 0, "nothing told of the first");

    let from = sink.events.lock().unwrap().len();
    // In words of its own: the same amend within the second is the same commit.
    let again = amend(&session, "amended again");
    let after = session.submit(again).expect("accepted").id;
    assert_eq!(write_answer(&sink, after).await, None);
    assert_eq!(write_settled(&sink, after).await, []);
    assert_eq!(sink.count(took_away), 1, "told of the one asked since");
    assert!(
        sink.events.lock().unwrap()[from..]
            .iter()
            .any(|e| matches!(e, SessionEvent::RefsLoaded { .. })),
        "and read behind"
    );
    session.close_and_wait().await;
}

/// The gates that hold a road off the page let a landed write go at git's
/// answer, ahead of what is read for the page — here over the network. A
/// failure they hear of with the answer that says it: the page it keeps is
/// to say why, and reads the remote's tags first.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_gates_wait_for_no_read_but_under_a_failure() {
    for refused in [false, true] {
        let (_bare, mut work) = a_tag_to_send();
        if refused {
            // The remote holds the name on another commit.
            work.git(&["push", "-q", "origin", "v1"]);
            work.commit_file("later.txt", "later\n", "later");
            work.git(&["tag", "-f", "v1"]);
        }
        let (sink, session) = opened(&work).await;
        quiet(&sink, &session).await;
        let (counted, at_read) = tokio::sync::oneshot::channel();
        let watched = Arc::clone(&session);
        as_it_starts(&sink, "ls-remote --tags -- origin", move || {
            counted
                .send((
                    watched.asked_writes_pending(),
                    watched.asked_writes_failed(),
                ))
                .expect("the test waits for the count");
        });
        let id = session
            .submit(FarTagWrite::Push {
                target: far_tag("origin", "v1"),
                expect: None,
            })
            .expect("accepted")
            .id;
        let at_read = bounded("the remote's tags read again", at_read)
            .await
            .expect("the hook ran");
        assert_eq!(write_answer(&sink, id).await.is_some(), refused);
        assert_eq!(
            at_read,
            (usize::from(refused), 0),
            "refused: {refused} — pending and failed as the tags are read"
        );
        assert_eq!(
            (
                session.asked_writes_pending(),
                session.asked_writes_failed()
            ),
            (0, u64::from(refused)),
            "refused: {refused} — at the answer"
        );
        session.close_and_wait().await;
    }
}
