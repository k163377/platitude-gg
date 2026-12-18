//! Handing git an identity, and reading back what it holds afterwards.

use super::*;

/// What a [`set_identity`] left behind, read back from git: the second of
/// the two `git config` calls can fail alone and leave half an identity,
/// and a repository-local setting can sit over a global write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityWrite {
    /// What git reports now at the level written: effective for
    /// [`set_identity`], the repository's own file alone for
    /// [`super::set_local_identity`] (the only level that shows an override).
    pub identity: Identity,
    /// git reports the name that was asked for.
    pub name_saved: bool,
    /// git reports the address that was asked for.
    pub email_saved: bool,
    /// git's message from the call that failed; empty when all succeeded.
    /// Unsaved with no message = a local setting sits over the global one.
    pub message: String,
}

impl IdentityWrite {
    /// Both halves are what was asked for; anything less shows as
    /// half-written.
    pub fn is_saved(&self) -> bool {
        self.name_saved && self.email_saved
    }
}

/// Records `user.name` and `user.email`, and answers what git holds after.
///
/// The pair cannot be made atomic: `git config` writes one key per
/// process, `--edit` takes no lock, a lock of this end's own would be a
/// second config writer, and libgit2 is ruled out (CLAUDE.md 絶対制約). A
/// half write (the new name over the old address) leaves
/// `Identity::is_complete()` true and would stay unnoticed, so the write
/// reads itself back and goes again once when it differs: the writes are
/// idempotent and contention clears by the second pass, while any other
/// failure answers the same however often asked, so two passes are all.
/// Not adopted: reading before the write and putting it back on failure —
/// the putting back meets the same lock.
///
/// A name git takes no commit by is refused — empty, or nothing but the
/// characters git drops ([`IdentityValues::name_refused`]): what git
/// refuses, and only at commit time (`Author identity unknown`, `name
/// consists only of disallowed characters`). The rest is git's to handle:
/// an empty address goes through as `<>`, git drops `<`, `>` and line
/// breaks from the author line, and the config write escapes `\n`, so
/// nothing is injected. The values arrive trimmed ([`IdentityValues`]).
pub async fn set_identity(
    executor: &GitExecutor,
    workdir: &Path,
    values: &IdentityValues,
    scope: ConfigScope,
    cancel: &CancellationToken,
) -> Result<IdentityWrite, GitError> {
    if values.name_refused() {
        return Err(refused_name(values));
    }

    let written = write_pair(executor, workdir, values, scope, cancel).await?;
    if written.is_saved() {
        return Ok(written);
    }
    write_pair(executor, workdir, values, scope, cancel).await
}

/// The refusal of a name git takes no commit by, in git's own terms.
pub(super) fn refused_name(values: &IdentityValues) -> GitError {
    GitError::Rejected {
        message: if values.name().is_empty() {
            "the name must not be empty".to_string()
        } else {
            "the name consists only of characters git drops".to_string()
        },
    }
}

/// One pass: both keys, then a read-back. Stops at the first failing call
/// but reads back either way — a failed call says nothing about what the
/// file now holds.
async fn write_pair(
    executor: &GitExecutor,
    workdir: &Path,
    values: &IdentityValues,
    scope: ConfigScope,
    cancel: &CancellationToken,
) -> Result<IdentityWrite, GitError> {
    let mut message = String::new();
    for (key, value) in [("user.name", values.name()), ("user.email", values.email())] {
        let mut cmd = GitCommand::new().cwd(workdir).arg("config");
        if scope == ConfigScope::Global {
            cmd = cmd.arg("--global");
        }
        // No `--`: `git config <key> -- <value>` stores "--" as the value;
        // a leading dash in the value is accepted as-is.
        cmd = cmd.args([key, value]);
        if let Err(e) = executor.run(cmd, cancel).await {
            // Shutting down is not a write that failed; it is no write.
            if e.is_cancelled() {
                return Err(e);
            }
            message = e.to_string();
            break;
        }
    }
    let config = configured(executor, workdir, cancel).await?;
    Ok(IdentityWrite {
        name_saved: config.identity.name.as_deref() == values.name_read(),
        email_saved: config.identity.email.as_deref() == values.email_read(),
        identity: config.identity,
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refusing;

    /// The executor runs nothing and the path is no repository, so a write
    /// that got past the refusal fails too: the count tells the two apart.
    #[tokio::test]
    async fn an_empty_name_is_refused_before_git_is_asked() {
        let (exec, asked) = refusing::git();
        let cancel = CancellationToken::new();

        set_identity(
            &exec,
            &refusing::nowhere(),
            &IdentityValues::new("   ", "e@example.com"),
            ConfigScope::Local,
            &cancel,
        )
        .await
        .expect_err("an empty name is refused");

        assert_eq!(asked.count(), 0, "nothing was asked of git");
    }

    /// A name of nothing but what git drops is refused the same way, at
    /// either level — git would take the write and refuse every commit.
    #[tokio::test]
    async fn a_name_git_drops_whole_is_refused_before_git_is_asked() {
        let (exec, asked) = refusing::git();
        let cancel = CancellationToken::new();
        let values = IdentityValues::new(",;", "e@example.com");

        set_identity(
            &exec,
            &refusing::nowhere(),
            &values,
            ConfigScope::Global,
            &cancel,
        )
        .await
        .expect_err("a name git drops whole is refused");
        super::super::set_local_identity(&exec, &refusing::nowhere(), &values, &cancel)
            .await
            .expect_err("here too");

        assert_eq!(asked.count(), 0, "nothing was asked of git");
    }
}
