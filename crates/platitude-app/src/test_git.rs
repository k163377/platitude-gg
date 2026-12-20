//! The git a test runs: what it is started on, and a repository to run it
//! in.

use std::path::Path;
use std::time::Duration;

use platitude_core::{GitCommand, GitExecutor};
use tokio_util::sync::CancellationToken;

/// The stock budget of a test's git, which no load breaks: a git that hangs
/// fails the test awaiting it by name. The product's decides by load
/// (ci/baseline/code-costs-windows-x64.md §テストとハーネス).
const HUNG: Duration = Duration::from_secs(900);

/// `PATH`'s git on [`HUNG`], kept off this machine's configuration and
/// keyrings, and finding no repository above the folders tests make
/// (`temp`).
pub(crate) fn executor() -> GitExecutor {
    // Nobody makes it, so git reads nothing there.
    let nowhere = crate::temp::root().join(".no-config");
    GitExecutor::new(platitude_core::process::path_git())
        .with_stock_timeout(HUNG)
        .with_env([
            ("GIT_CONFIG_GLOBAL", nowhere.join("global-config").into()),
            ("GIT_CONFIG_NOSYSTEM", "1".into()),
            ("GNUPGHOME", nowhere.join("gnupg").into()),
            ("XDG_CONFIG_HOME", nowhere.into_os_string()),
            ("GIT_CEILING_DIRECTORIES", crate::temp::root().into()),
        ])
}

/// A repository of its own at `folder`.
pub(crate) async fn init(executor: &GitExecutor, folder: &Path) {
    std::fs::create_dir_all(folder).expect("the repository's folder");
    executor
        .run(
            GitCommand::new().cwd(folder).args(["init", "-q"]),
            &CancellationToken::new(),
        )
        .await
        .expect("git init");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tests_git_is_not_on_the_products_clock() {
        let product = GitExecutor::new("git").stock_timeout();
        assert!(executor().stock_timeout() > product);
    }
}
