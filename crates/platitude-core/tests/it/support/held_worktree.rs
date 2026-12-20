//! A session beside another worktree that one of its reads is held in.

use std::path::PathBuf;
use std::sync::Arc;

use platitude_core::details::DiffTarget;
use platitude_core::operation::OperationId;
use platitude_core::session::{Recording, RepoSession, SessionEvent, TreeWrite};
use platitude_core::worktrees;

use super::repo::{TestRepo, barrier_filter};
use super::session::{CaptureSink, TestSession, opened_at, quiet, write_answer, write_settled};

/// The worktree whose folder is `folder`, as `git worktree list` spells it.
pub fn listed_path(repo: &mut TestRepo, folder: &str) -> Option<String> {
    repo.git(&["worktree", "list", "--porcelain"])
        .lines()
        .filter_map(|line| line.strip_prefix("worktree "))
        .find(|path| path.ends_with(&format!("/{folder}")))
        .map(str::to_string)
}

/// What the move's line holds.
pub const MOVE: &str = "worktree move";

/// Whether `event` is the ask of a command whose line holds `words`.
pub fn asks(event: &SessionEvent, words: &str) -> bool {
    matches!(event, SessionEvent::CommandStarted { display, .. } if display.contains(words))
}

/// One command: the events it was asked at and ended at.
#[derive(Debug)]
pub struct Ran {
    pub display: String,
    pub began: usize,
    pub ended: Option<usize>,
}

/// A session beside another worktree whose `held.txt` was changed in place:
/// git reads its bytes to tell, through a clean filter that holds that git —
/// standing in the worktree's folder — until `release` exists.
pub struct BesideAHeldWorktree {
    pub repo: TestRepo,
    pub from: String,
    pub to: String,
    pub release: PathBuf,
    pub sink: Arc<CaptureSink>,
    pub session: TestSession,
    /// Where the events of what the test asks for start: the opening is over.
    settled: usize,
}

impl BesideAHeldWorktree {
    pub async fn open() -> Self {
        let mut repo = TestRepo::init();
        repo.commit_file(".gitattributes", "held.txt filter=hold\n", "attributes");
        repo.commit_file("held.txt", "1\n", "root");
        let at = repo.path.with_file_name("read");
        repo.git(&["worktree", "add", "--detach", &at.to_string_lossy()]);
        let from = listed_path(&mut repo, "read").expect("git lists the new worktree");
        // The same length: a file of another size is changed without a look
        // at its bytes.
        std::fs::write(at.join("held.txt"), "2\n").expect("the worktree's file changes");
        let (sink, session) = opened_at(&repo.path).await;
        quiet(&sink, &session).await;
        // Wired once nothing of the opening is left to run into it.
        let release = repo.path.with_file_name("release");
        repo.git(&["config", "filter.hold.clean", &barrier_filter(&release)]);
        repo.git(&["config", "filter.hold.required", "true"]);
        session.set_recording(Recording::WithBackground);
        let settled = sink.events.lock().unwrap().len();
        Self {
            to: worktrees::renamed_worktree_path(&from, "read-renamed"),
            repo,
            from,
            release,
            sink,
            session,
            settled,
        }
    }

    pub fn changed(&self) -> DiffTarget {
        DiffTarget::Unstaged {
            path: "held.txt".to_string(),
        }
    }

    pub fn rename(&self) -> OperationId {
        self.session
            .submit(TreeWrite::MoveWorktree {
                from: self.from.clone(),
                to: self.to.clone(),
                name: "read".into(),
            })
            .map(|asked| asked.id)
            .expect("accepted")
    }

    /// The commands of what the test asked for, in the order of their asks,
    /// and which of them is the move.
    pub fn commands(&self) -> (Vec<Ran>, usize) {
        let events = self.sink.events.lock().unwrap();
        let events = &events[self.settled..];
        let end_of = |run: u64| {
            events.iter().position(
                |event| matches!(event, SessionEvent::CommandFinished { id, .. } if *id == run),
            )
        };
        let ran: Vec<_> = events
            .iter()
            .enumerate()
            .filter_map(|(began, event)| match event {
                SessionEvent::CommandStarted { id, display, .. } => Some(Ran {
                    display: display.clone(),
                    began,
                    ended: end_of(*id),
                }),
                _ => None,
            })
            .collect();
        let moved = ran
            .iter()
            .position(|run| run.display.contains(MOVE))
            .expect("the move was asked of git");
        (ran, moved)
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

    /// The pane's read `ask` makes of the worktree is under way as the rename
    /// is asked for — its git whose line holds `words` is the one held: every
    /// git of the read ends before git moves the folder, and it moves.
    pub async fn moves_behind(mut self, words: &str, ask: impl FnOnce(&Arc<RepoSession>, &Self)) {
        ask(&self.session, &self);
        self.asked_of_git(words).await;
        // Let go as the rename's turn comes, so the rename meets a read under
        // way.
        let release = self.release.clone();
        self.sink.hook_once(
            |event| matches!(event, SessionEvent::WriteStarted { .. }),
            move || std::fs::write(release, "").expect("the read is let go"),
        );
        let id = self.rename();

        let answer = write_answer(&self.sink, id).await;
        let (ran, moved) = self.commands();
        let under_way: Vec<_> = ran[..moved]
            .iter()
            .filter(|run| run.ended.is_none_or(|ended| ended > ran[moved].began))
            .collect();
        assert!(
            under_way.is_empty(),
            "git moved the folder with these standing in it: {under_way:#?}"
        );
        assert_eq!(answer, None, "git moved it");
        assert!(listed_path(&mut self.repo, "read-renamed").is_some());
        write_settled(&self.sink, id).await;
        self.session.close_and_wait().await;
    }
}
