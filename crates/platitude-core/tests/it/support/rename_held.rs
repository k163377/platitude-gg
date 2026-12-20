//! A `git branch -m` held between the old name going and the new one.

use super::repo::{TestRepo, barrier_hook};
use super::wait::bounded;

/// A `git branch -m` of the branch HEAD is on, held where HEAD is on no ref:
/// the `reference-transaction` hook's `committed` of the old name taken
/// away — the new name is written outside any transaction, and HEAD is
/// pointed at it by the next one (measured on 2.55: `rev-parse --verify
/// --quiet` of `HEAD` and of `HEAD~1` exit 1 there). The hook says it has
/// arrived with a file and holds git until it is let go
/// ([`barrier_hook`]); dropping the hold lets it go, a test that failed
/// before its end too.
pub struct RenameHeld {
    arrived: std::path::PathBuf,
    release: std::path::PathBuf,
}

impl RenameHeld {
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
        bounded("the rename reached HEAD on no ref", async {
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
