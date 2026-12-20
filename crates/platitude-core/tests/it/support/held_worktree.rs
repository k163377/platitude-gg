//! A session beside another worktree that one of its reads is held in, for
//! the writes that take that worktree's folder: a move, a removal. And, of any
//! worktree's folder, the path git lists it under and another repository put
//! in its place.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use platitude_core::details::DiffTarget;
use platitude_core::operation::OperationId;
use platitude_core::session::{Recording, RepoSession, SessionEvent, TreeWrite};

use super::repo::{TestRepo, barrier_filter};
use super::session::{CaptureSink, TestSession, opened_at, quiet, write_answer, write_settled};
use super::wait::bounded;

/// The path of the worktree whose folder is `folder`, as `git worktree list`
/// spells it; `None` where git lists none. The app stands the pane on that
/// spelling (`Carried::path`), which a temp path spelled by hand need not
/// match (a short 8.3 name on Windows).
pub fn listed_path(repo: &mut TestRepo, folder: &str) -> Option<String> {
    repo.git(&["worktree", "list", "--porcelain"])
        .lines()
        .filter_map(|line| line.strip_prefix("worktree "))
        .find(|path| path.ends_with(&format!("/{folder}")))
        .map(str::to_string)
}

/// Another repository in the folder of a worktree of `repo`, its files in the
/// worktree's place. git lists the entry as before: it asks only whether a
/// `.git` is there.
pub fn another_repository_in(repo: &mut TestRepo, worktree: &Path) {
    std::fs::remove_dir_all(worktree).expect("the worktree's folder is cleared");
    repo.git(&["init", "-q", &worktree.to_string_lossy()]);
    std::fs::write(worktree.join("theirs.txt"), "t\n").expect("a file of the other repository");
}

/// What the line of a read of a worktree's files holds, the pane's or its
/// row's.
pub const FILES: &str = "status --porcelain";
/// What the line of a read of a file's diff holds.
pub const DIFF: &str = "diff --no-ext-diff";

/// Whether `event` is the ask of a command whose line holds `words`.
pub fn asks(event: &SessionEvent, words: &str) -> bool {
    matches!(event, SessionEvent::CommandStarted { display, .. } if display.contains(words))
}

/// One command: the events it was asked at and ended at.
#[derive(Debug)]
pub struct Ran {
    display: String,
    /// Whether the write ran it, not a read.
    of_the_write: bool,
    began: usize,
    ended: Option<usize>,
}

impl Ran {
    /// Whether its line holds `words`.
    pub fn holds(&self, words: &str) -> bool {
        self.display.contains(words)
    }
}

/// A session beside another worktree whose `held.txt` was written over in
/// place: git reads its bytes to tell a change, through a clean filter that
/// holds that git — standing in the worktree's folder — until `release`
/// exists.
pub struct BesideAHeldWorktree {
    pub repo: TestRepo,
    /// The worktree, as git lists it; its folder is `read`.
    pub at: String,
    pub release: PathBuf,
    pub sink: Arc<CaptureSink>,
    pub session: TestSession,
    /// Where the events of what the test asks for start: the opening is over.
    settled: usize,
}

impl BesideAHeldWorktree {
    /// `held` is what `held.txt` was written over with: the committed
    /// `1\n` again leaves the worktree clean.
    pub async fn open(held: &str) -> Self {
        let mut repo = TestRepo::init();
        repo.commit_file(".gitattributes", "held.txt filter=hold\n", "attributes");
        repo.commit_file("held.txt", "1\n", "root");
        assert_eq!(held.len(), 2, "git tells another size without a look");
        let folder = repo.path.with_file_name("read");
        repo.git(&["worktree", "add", "--detach", &folder.to_string_lossy()]);
        let at = listed_path(&mut repo, "read").expect("git lists the new worktree");
        std::fs::write(folder.join("held.txt"), held).expect("the worktree's file is written");
        let (sink, session) = opened_at(&repo.path).await;
        quiet(&sink, &session).await;
        // Wired once nothing of the opening is left to run into it.
        let release = repo.path.with_file_name("release");
        repo.git(&["config", "filter.hold.clean", &barrier_filter(&release)]);
        repo.git(&["config", "filter.hold.required", "true"]);
        session.set_recording(Recording::WithBackground);
        let settled = sink.events.lock().unwrap().len();
        Self {
            repo,
            at,
            release,
            sink,
            session,
            settled,
        }
    }

    /// `held.txt` as the pane opens it.
    pub fn file(&self) -> DiffTarget {
        DiffTarget::Unstaged {
            path: "held.txt".to_string(),
        }
    }

    pub fn submit(&self, write: TreeWrite) -> OperationId {
        self.session
            .submit(write)
            .map(|asked| asked.id)
            .expect("accepted")
    }

    /// The commands of what the test asked for, in the order of their asks.
    fn commands(&self) -> Vec<Ran> {
        let events = self.sink.events.lock().unwrap();
        let events = &events[self.settled..];
        let end_of = |run: u64| {
            events.iter().position(
                |event| matches!(event, SessionEvent::CommandFinished { id, .. } if *id == run),
            )
        };
        events
            .iter()
            .enumerate()
            .filter_map(|(began, event)| match event {
                SessionEvent::CommandStarted {
                    id,
                    display,
                    operation,
                    ..
                } => Some(Ran {
                    display: display.clone(),
                    of_the_write: operation.is_some(),
                    began,
                    ended: end_of(*id),
                }),
                _ => None,
            })
            .collect()
    }

    /// What was asked of git while the write's command whose line holds
    /// `words` was at it.
    pub fn beside(&self, words: &str) -> Vec<Ran> {
        let mut ran = self.commands();
        let at = ran
            .iter()
            .position(|run| run.of_the_write && run.holds(words))
            .expect("the write asked it of git");
        let over = ran[at].ended.expect("git answered it");
        ran.split_off(at + 1)
            .into_iter()
            .filter(|run| run.began < over)
            .collect()
    }

    /// Waits until a command whose line holds `words` is asked of git.
    pub async fn asked_of_git(&self, words: &str) {
        self.sink
            .wait_for(words, |events| {
                events[self.settled..]
                    .iter()
                    .any(|event| asks(event, words))
                    .then_some(())
            })
            .await;
    }

    /// The pane's list and the diff of the file open in it, once both reads
    /// have answered: the worktree the list is of and whether it holds a
    /// change, and the file.
    pub async fn the_panes_reads(&self) -> ((String, bool), DiffTarget) {
        self.sink
            .wait_for("both reads' answers", |events| {
                let files = events.iter().find_map(|event| match event {
                    SessionEvent::CarriedStatusLoaded { path, status, .. } => {
                        Some((path.clone(), status.is_dirty()))
                    }
                    _ => None,
                })?;
                let diff = events.iter().find_map(|event| match event {
                    SessionEvent::DiffLoaded { target, .. } => Some(target.clone()),
                    _ => None,
                })?;
                Some((files, diff))
            })
            .await
    }

    /// The read `read` makes of the worktree is under way as `write` is
    /// asked for — its git whose line holds `words` is the one held: every
    /// git of the read ends before the write's first is asked for, and the
    /// write lands.
    pub async fn lands_behind(
        &self,
        words: &str,
        read: impl FnOnce(&Arc<RepoSession>, &Self),
        write: TreeWrite,
    ) {
        read(&self.session, self);
        self.asked_of_git(words).await;
        let id = self.submit(write);
        // Let go once the write's turn has come, so the write meets a read
        // under way — and the reads the press asks for of this tree are
        // over, so what is under way stands in the worktree.
        self.sink
            .wait_for("the write's turn", |events| {
                events[self.settled..]
                    .iter()
                    .any(|event| matches!(event, SessionEvent::WriteStarted { .. }))
                    .then_some(())
            })
            .await;
        bounded("the press's reads", self.session.wait_for_snapshot_reads()).await;
        bounded("the press's graph", self.session.wait_for_graph_passes()).await;
        std::fs::write(&self.release, "").expect("the read is let go");

        let answer = write_answer(&self.sink, id).await;
        let ran = self.commands();
        let first = ran
            .iter()
            .position(|run| run.of_the_write)
            .expect("the write asked something of git");
        let under_way: Vec<_> = ran[..first]
            .iter()
            .filter(|run| run.ended.is_none_or(|ended| ended > ran[first].began))
            .collect();
        assert!(
            under_way.is_empty(),
            "the write began with these under way: {under_way:#?}"
        );
        assert_eq!(answer, None, "git did it");
        write_settled(&self.sink, id).await;
    }
}
