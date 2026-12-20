//! A `git branch -m` held between the old name going and the new one.

use std::sync::Arc;
use std::thread::JoinHandle;

use platitude_core::session::SessionEvent;

use super::exec::beside;
use super::repo::{TestRepo, barrier_hook};
use super::session::{CaptureSink, is_refs_spawn};
use super::wait::bounded;

/// A `git branch -m` held where git has the branch by neither name: in the
/// `reference-transaction` hook's `committed` of the old name taken away —
/// the new name is written outside any transaction. Where HEAD is on the
/// branch it is on no ref there, pointed at the new name by the next
/// transaction (measured on 2.55: `rev-parse --verify --quiet` of `HEAD`
/// and of `HEAD~1` exit 1 there). The hook says it has arrived with a file
/// and holds git until it is let go ([`barrier_hook`]); dropping the hold
/// lets it go, a test that failed before its end too.
pub struct RenameHeld {
    arrived: std::path::PathBuf,
    release: std::path::PathBuf,
}

impl RenameHeld {
    /// The hold in place for the next rename of `branch` in `repo`, whoever
    /// runs it.
    pub fn install(repo: &TestRepo, branch: &str) -> Self {
        let arrived = repo.path.with_file_name("rename-arrived");
        let release = repo.path.with_file_name("rename-release");
        let said = arrived.to_string_lossy().replace('\\', "/");
        repo.write_hook(
            "reference-transaction",
            &format!(
                "if [ \"$1\" = committed ] && grep -q ' refs/heads/{branch}$'; then\n\
                 : > \"{said}\"\n{}fi\n",
                barrier_hook(&release)
            ),
        );
        Self { arrived, release }
    }

    /// Waits for git to reach the hold.
    pub async fn reached(self) -> Self {
        bounded("the rename took the old name away", async {
            while !self.arrived.exists() {
                // waits(paced): the hook's file is its arrival and ends the loop; the sleep only spaces the looks
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await;
        self
    }
}

impl Drop for RenameHeld {
    fn drop(&mut self) {
        // Not a second panic in a test unwinding: the hook leaves at its own
        // cap where this did not land.
        drop(std::fs::write(&self.release, b"go"));
    }
}

/// `from` renamed to `to` by a git beside the session, held by neither
/// name ([`RenameHeld`]). Answers the hold, and the git to join once it is
/// let go.
pub async fn renaming_beside(
    repo: &TestRepo,
    from: &'static str,
    to: &'static str,
) -> (RenameHeld, JoinHandle<String>) {
    let held = RenameHeld::install(repo, from);
    let dir = repo.path.clone();
    let git = std::thread::spawn(move || beside(&dir, &["branch", "-m", from, to]));
    (held.reached().await, git)
}

/// [`renaming_beside`], let through as the `listings`-th refs listing
/// `sink` hears of from here on ends: whoever reads that one has the branch
/// by neither name, and the rename is over before it goes on. The session's
/// background reads have to be recorded, and the test needs two workers
/// (`CaptureSink::hook_once`).
pub async fn renamed_past_listings(
    repo: &TestRepo,
    sink: &Arc<CaptureSink>,
    (from, to): (&'static str, &'static str),
    listings: usize,
) {
    let (held, git) = renaming_beside(repo, from, to).await;
    let begun = std::sync::Mutex::new(Vec::new());
    sink.hook_once(
        move |event| {
            let mut begun = begun.lock().unwrap();
            match event {
                SessionEvent::CommandStarted { id, .. } if is_refs_spawn(event) => {
                    begun.push(*id);
                    false
                }
                SessionEvent::CommandFinished { id, .. } => {
                    begun.len() == listings && begun.last() == Some(id)
                }
                _ => false,
            }
        },
        move || {
            drop(held);
            git.join().expect("the rename landed");
        },
    );
}
