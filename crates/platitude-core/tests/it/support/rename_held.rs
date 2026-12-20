//! A `git branch -m` held midway: between the old name going and the new
//! one, or between the new one and HEAD's move to it.

use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;

use platitude_core::session::SessionEvent;

use super::exec::beside;
use super::repo::{HOLD_CAP_SECS, TestRepo, barrier_hook};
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
///
/// [`Self::install_before_head`] holds the branch HEAD is on one step later.
pub struct RenameHeld {
    /// There once git is at the hold.
    arrived: PathBuf,
    release: Release,
}

/// What lets a held git go.
enum Release {
    /// The hook waits for this file.
    Made(PathBuf),
    /// git waits for this lock to go.
    Gone(PathBuf),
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
        Self {
            arrived,
            release: Release::Made(release),
        }
    }

    /// The hold in place for the next rename to `to` of `branch`, the one
    /// HEAD is on in `repo`: git has the branch by its new name and HEAD is
    /// on the old one still. What holds git is HEAD's lock, which no hook
    /// does on every version (an older git runs none for HEAD's move). git
    /// takes it for the old name's going too, so the hook leaves it behind
    /// that; the git has to wait for it ([`renaming_head_beside`]).
    pub fn install_before_head(repo: &TestRepo, branch: &str, to: &str) -> Self {
        let git_dir = repo.path.join(".git");
        let lock = git_dir.join("HEAD.lock");
        repo.write_hook(
            "reference-transaction",
            &format!(
                "if [ \"$1\" = committed ] && grep -q ' refs/heads/{branch}$'; then\n\
                 : > \"{}\"\nfi\n",
                lock.to_string_lossy().replace('\\', "/")
            ),
        );
        Self {
            arrived: git_dir.join("refs/heads").join(to),
            release: Release::Gone(lock),
        }
    }

    /// Waits for git to reach the hold.
    pub async fn reached(self) -> Self {
        bounded("the rename reached the hold", async {
            while !self.arrived.exists() {
                // waits(paced): the file is its arrival and ends the loop; the sleep only spaces the looks
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await;
        self
    }
}

impl Drop for RenameHeld {
    fn drop(&mut self) {
        // Not a second panic in a test unwinding: where this did not land —
        // the lock not there yet, for a test that failed before git was at
        // the hold —, the hook's wait and git's for the lock both end at
        // `HOLD_CAP_SECS`.
        drop(match &self.release {
            Release::Made(file) => std::fs::write(file, b"go"),
            // Moved away, not deleted: git waits only while the lock is
            // there, and on Windows a file being deleted fails its next try
            // with another error, which ends the rename.
            Release::Gone(lock) => std::fs::rename(lock, lock.with_file_name("given-back")),
        });
    }
}

/// A rename under way beside the session: its hold, and the git to join
/// once that is let go.
pub type Renaming = (RenameHeld, JoinHandle<String>);

/// `from` renamed to `to` by a git beside the session, held by neither
/// name ([`RenameHeld`]).
pub async fn renaming_beside(repo: &TestRepo, from: &'static str, to: &'static str) -> Renaming {
    let held = RenameHeld::install(repo, from);
    let dir = repo.path.clone();
    let git = std::thread::spawn(move || beside(&dir, &["branch", "-m", from, to]));
    (held.reached().await, git)
}

/// [`renaming_beside`] for `from` the branch HEAD is on, held before HEAD
/// is moved to `to` ([`RenameHeld::install_before_head`]).
pub async fn renaming_head_beside(
    repo: &TestRepo,
    from: &'static str,
    to: &'static str,
) -> Renaming {
    let held = RenameHeld::install_before_head(repo, from, to);
    let dir = repo.path.clone();
    let git = std::thread::spawn(move || {
        let wait = format!("core.filesRefLockTimeout={}", HOLD_CAP_SECS * 1000);
        beside(&dir, &["-c", &wait, "branch", "-m", from, to])
    });
    (held.reached().await, git)
}

/// [`renaming_beside`], let through as the `listings`-th refs listing
/// `sink` hears of from here on ends: whoever reads that one has the branch
/// by neither name, and the rename is over before it goes on.
pub async fn renamed_past_listings(
    repo: &TestRepo,
    sink: &Arc<CaptureSink>,
    (from, to): (&'static str, &'static str),
    listings: usize,
) {
    let renaming = renaming_beside(repo, from, to).await;
    let_go_past(sink, renaming, is_refs_spawn, listings);
}

/// Lets `held` through as the `runs`-th command `which` takes by its start
/// ends, of the ones `sink` hears of from here on: the rename is over before
/// whoever ran it goes on. The session's background reads have to be
/// recorded, and the test needs two workers (`CaptureSink::hook_once`).
pub fn let_go_past(
    sink: &CaptureSink,
    (held, git): Renaming,
    which: impl Fn(&SessionEvent) -> bool + Send + 'static,
    runs: usize,
) {
    let begun = std::sync::Mutex::new(Vec::new());
    sink.hook_once(
        move |event| {
            let mut begun = begun.lock().unwrap();
            match event {
                SessionEvent::CommandStarted { id, .. } if which(event) => {
                    begun.push(*id);
                    false
                }
                SessionEvent::CommandFinished { id, .. } => {
                    begun.len() == runs && begun.last() == Some(id)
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
