//! An entry's apply or pop that would conflict in files holding work here:
//! turned down before git runs it, with nothing written
//! (`session::stash_landing`) — and one that conflicts elsewhere, which
//! lands.

use crate::support::session::{CaptureSink, TestSession, opened};
use crate::support::{TestRepo, oid};
use platitude_core::OperationId;
use platitude_core::report::{ReportKind, WriteReport};
use platitude_core::session::{SessionEvent, StashWrite};

/// The working tree and the index as `status` lists them, and HEAD.
fn state(repo: &mut TestRepo) -> (String, String) {
    (
        repo.git(&["status", "--porcelain=v2", "-uall"]),
        repo.git(&["rev-parse", "HEAD"]),
    )
}

fn read(repo: &TestRepo, rel: &str) -> Option<String> {
    std::fs::read_to_string(repo.path.join(rel)).ok()
}

/// One entry on the stash: a change to `notes.md` on the line work here
/// changes too, a new `added.md`, a change to `other.md` and an untracked
/// `u.txt`. Here: `notes.md` changed, unstaged, `keep.md` staged, and
/// `mine.md` — which the entry does not touch — changed, unstaged.
fn over_work_here() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.write_file("notes.md", "# notes\nfirst\n");
    repo.write_file("mine.md", "x\n");
    repo.commit_file("other.md", "a\n", "root");
    repo.git(&["add", "notes.md", "mine.md"]);
    repo.git(&["commit", "-q", "-m", "notes"]);
    repo.write_file("notes.md", "# notes\nfrom the stash\n");
    repo.write_file("added.md", "new from the stash\n");
    repo.git(&["add", "added.md"]);
    repo.write_file("other.md", "b\n");
    repo.write_file("u.txt", "from the stash\n");
    repo.git(&["stash", "push", "--include-untracked", "-m", "held"]);
    repo.write_file("notes.md", "# notes\nmy own edit\n");
    repo.write_file("keep.md", "staged here\n");
    repo.git(&["add", "keep.md"]);
    repo.write_file("mine.md", "my work, not in the stash\n");
    repo
}

async fn answered(sink: &CaptureSink, id: OperationId) -> (Option<String>, Option<WriteReport>) {
    sink.wait_for("the stash write's answer", |evs| {
        evs.iter().find_map(|e| match e {
            SessionEvent::WriteFinished {
                id: got,
                error,
                report,
                ..
            } if *got == id => Some((error.clone(), report.clone())),
            _ => None,
        })
    })
    .await
}

/// What a press answered, and the commands its write ran.
struct Answer {
    error: Option<String>,
    report: Option<WriteReport>,
    commands: Vec<String>,
}

impl Answer {
    fn ran(&self, command: &str) -> bool {
        self.commands.iter().any(|ran| ran.contains(command))
    }

    /// The report's kind and files.
    fn turned_down(&self) -> Option<(ReportKind, Vec<String>)> {
        self.report.as_ref().map(|r| (r.kind, r.files.clone()))
    }
}

/// The apply (`pop` false) or the pop of the only entry, through a session
/// opened for it.
async fn pressed(
    repo: &mut TestRepo,
    sink: &CaptureSink,
    session: &TestSession,
    pop: bool,
) -> Answer {
    let at = oid(&repo.git(&["rev-parse", "stash@{0}"]));
    let from = sink.events.lock().unwrap().len();
    let id = session
        .submit(if pop {
            StashWrite::Pop { oid: at }
        } else {
            StashWrite::Apply { oid: at }
        })
        .map(|asked| asked.id)
        .expect("the session is open");
    let (error, report) = answered(sink, id).await;
    Answer {
        error,
        report,
        commands: sink.commands_since(from),
    }
}

/// What every turned-down apply over `over_work_here` leaves: the tree and
/// the index as they were, each file as it was, the entry listed.
fn as_it_was(repo: &mut TestRepo, before: &(String, String), case: &str) {
    assert_eq!(&state(repo), before, "{case}");
    assert_eq!(
        read(repo, "notes.md").as_deref(),
        Some("# notes\nmy own edit\n"),
        "{case}"
    );
    assert_eq!(read(repo, "other.md").as_deref(), Some("a\n"), "{case}");
    assert_eq!(read(repo, "added.md"), None, "{case}");
    assert_eq!(
        read(repo, "mine.md").as_deref(),
        Some("my work, not in the stash\n"),
        "{case}: work on a file the entry does not touch"
    );
    assert_eq!(read(repo, "u.txt"), None, "{case}");
    assert_eq!(repo.git(&["stash", "list"]).lines().count(), 1, "{case}");
}

/// Turned down before git runs the apply: the conflict read ahead names the
/// file, and nothing is written — no apply in the log.
#[tokio::test(flavor = "multi_thread")]
async fn a_conflict_over_work_here_is_turned_down_with_nothing_written() {
    for pop in [false, true] {
        let mut repo = over_work_here();
        let before = state(&mut repo);
        let (sink, session) = opened(&repo).await;

        let answer = pressed(&mut repo, &sink, &session, pop).await;
        session.close_and_wait().await;

        assert!(answer.error.is_some(), "pop {pop}");
        assert_eq!(
            answer.turned_down(),
            Some((ReportKind::StashWorkInTheWay, vec!["notes.md".to_string()])),
            "pop {pop}"
        );
        assert!(
            !answer.ran("stash apply"),
            "pop {pop}: {:?}",
            answer.commands
        );
        as_it_was(&mut repo, &before, &format!("pop {pop}"));
    }
}

/// A conflict in a file with no work here lands, and a pop tells the entry
/// was kept, as on a clean tree.
#[tokio::test(flavor = "multi_thread")]
async fn a_conflict_away_from_work_here_lands_and_is_told() {
    let mut repo = TestRepo::init();
    repo.commit_file("notes.md", "# notes\nfirst\n", "root");
    repo.write_file("notes.md", "# notes\nfrom the stash\n");
    repo.git(&["stash", "push", "-m", "held"]);
    repo.commit_file("notes.md", "# notes\non main\n", "on main");
    repo.write_file("keep.md", "staged here\n");
    repo.git(&["add", "keep.md"]);
    let (sink, session) = opened(&repo).await;
    let from = sink.events.lock().unwrap().len();

    let answer = pressed(&mut repo, &sink, &session, true).await;
    session.close_and_wait().await;

    assert_eq!((answer.error, answer.report), (None, None));
    let told = sink.events.lock().unwrap()[from..]
        .iter()
        .find_map(|e| match e {
            SessionEvent::StashTold { report, .. } => Some((report.kind, report.files.clone())),
            _ => None,
        });
    assert_eq!(
        told,
        Some((ReportKind::StashKept, vec!["notes.md".to_string()]))
    );
}
