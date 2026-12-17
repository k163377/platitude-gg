//! An entry pressed in a session, and what the press answered and left:
//! the press, the reads of the tree after it, and the scenes more than one
//! file of `stash_apply` starts from.

use std::sync::Arc;

use crate::support::session::{CaptureSink, opened};
use crate::support::{TestRepo, oid};
use platitude_core::OperationId;
use platitude_core::report::{ReportKind, WriteReport};
use platitude_core::session::{SessionEvent, StashWrite};

/// What a press answered: git's error, the report the notice bar is written
/// from, what the landing told (`SessionEvent::StashTold`), and the
/// commands the write ran.
pub(super) struct Answer {
    pub(super) error: Option<String>,
    pub(super) report: Option<WriteReport>,
    pub(super) told: Option<WriteReport>,
    pub(super) commands: Vec<String>,
}

impl Answer {
    pub(super) fn ran(&self, command: &str) -> bool {
        self.commands.iter().any(|ran| ran.contains(command))
    }

    pub(super) fn told(&self) -> Option<(ReportKind, Vec<String>)> {
        self.told.as_ref().map(|r| (r.kind, r.files.clone()))
    }
}

/// The working tree and the index as `status` lists them, and HEAD: what a
/// refusal leaves as it found.
pub(super) fn state(repo: &mut TestRepo) -> (String, String) {
    (
        repo.git(&["status", "--porcelain=v2", "-uall"]),
        repo.git(&["rev-parse", "HEAD"]),
    )
}

/// `a.txt` committed, and one entry on the stash holding a change to it and
/// an untracked `u.txt`, the tree clean again.
pub(super) fn holding_untracked() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "base\n", "root");
    repo.write_file("a.txt", "stashed\n");
    repo.write_file("u.txt", "from the stash\n");
    repo.git(&["stash", "push", "--include-untracked", "-m", "held"]);
    repo
}

pub(super) fn read(repo: &TestRepo, rel: &str) -> Option<String> {
    std::fs::read_to_string(repo.path.join(rel)).ok()
}

pub(super) fn listed(repo: &mut TestRepo) -> usize {
    repo.git(&["stash", "list"]).lines().count()
}

/// The apply (`pop` false) or the pop of the only entry, and what it
/// answered.
pub(super) async fn pressed(repo: &mut TestRepo, pop: bool) -> Answer {
    pressed_with(repo, pop, |_| {}).await
}

/// [`pressed`], `arm` given the session's sink before the press.
pub(super) async fn pressed_with(
    repo: &mut TestRepo,
    pop: bool,
    arm: impl FnOnce(&Arc<CaptureSink>),
) -> Answer {
    let at = oid(&repo.git(&["rev-parse", "stash@{0}"]));
    let (sink, session) = opened(repo).await;
    arm(&sink);
    let from = sink.events.lock().unwrap().len();
    let id = session
        .submit(if pop {
            StashWrite::Pop { oid: at }
        } else {
            StashWrite::Apply { oid: at }
        })
        .map(|asked| asked.id)
        .expect("the session is open");
    let (error, report) = answered(&sink, id).await;
    session.close_and_wait().await;
    // Told inside the write's task, ahead of its answer.
    let told = sink.events.lock().unwrap()[from..]
        .iter()
        .find_map(|e| match e {
            SessionEvent::StashTold { report, .. } => Some(report.clone()),
            _ => None,
        });
    Answer {
        error,
        report,
        told,
        commands: sink.commands_since(from),
    }
}

pub(super) async fn answered(
    sink: &CaptureSink,
    id: OperationId,
) -> (Option<String>, Option<WriteReport>) {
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

/// `f` committed, an entry changing it and `b.txt`, and a commit since that
/// deletes `f` and ignores it.
pub(super) fn deleted_and_ignored_since() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.commit_file("f", "base\n", "root");
    repo.commit_file("b.txt", "b\n", "b");
    repo.write_file("f", "stashed\n");
    repo.write_file("b.txt", "b stashed\n");
    repo.git(&["stash", "push", "-q"]);
    repo.git(&["rm", "-q", "f"]);
    repo.write_file(".gitignore", "f\n");
    repo.git(&["add", ".gitignore"]);
    repo.git(&["commit", "-q", "-m", "drop f"]);
    repo
}
