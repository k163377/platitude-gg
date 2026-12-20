//! The stash rename git does not have: `commit-tree`, `stash store`, then
//! drop the old entry. The order decides which step is safe to have run
//! alone if the next one fails. Done without a question, as a tag's is:
//! the work stays, only the old label goes.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::oid::Oid;
use crate::process::{GitCommand, GitExecutor};

/// Renames a stash entry: the label the list shows. git has none, so the
/// entry's commit is rewritten with the new message and nothing else
/// (same tree, parents, identities and dates), which keeps the list and
/// the commit saying the same thing. The entry moves to the top of the
/// list (a reflog only grows at the front) and its commit id changes
/// (nothing but the reflog points at a stash).
///
/// The old entry is dropped last, found again by its commit past the one
/// `store` put on top ([`super::place`]): keeping both entries is a mess,
/// losing the work is worse. One taken off the list elsewhere by then
/// leaves the new entry alone, which is the rename done.
///
/// `oid` is the entry the screen chose: a push or drop made elsewhere
/// since moves every number, so the entry is read and dropped by its commit,
/// wherever it stands. One that has left the list is turned down before
/// anything is written.
///
/// Every refusal is a report, as a branch's and a tag's are: git turning
/// the new entry down — another git holding the stash's lock, mostly —
/// before it went in ([`crate::report::stash_not_renamed`]), and the old
/// one staying beside it after ([`crate::report::half_renamed`]), named by
/// the label it had, as the screen names an entry.
///
/// Answers the entry's commit now: an entry is its commit, so a renamed one
/// is another.
pub async fn rename(
    executor: &GitExecutor,
    workdir: &Path,
    oid: Oid,
    message: &str,
    cancel: &CancellationToken,
) -> Result<Oid, GitError> {
    let was = super::place(executor, workdir, oid, cancel).await?.message;
    let entry = read_entry(executor, workdir, oid, cancel)
        .await
        .map_err(crate::report::stash_not_renamed)?;
    let mut cmd = GitCommand::new()
        .cwd(workdir)
        .args(["commit-tree", &entry.tree]);
    for parent in &entry.parents {
        cmd = cmd.args(["-p", parent]);
    }
    let out = executor
        .run(
            cmd.args(["-m", message])
                .env("GIT_AUTHOR_NAME", &entry.author_name)
                .env("GIT_AUTHOR_EMAIL", &entry.author_email)
                .env("GIT_AUTHOR_DATE", &entry.author_date)
                .env("GIT_COMMITTER_NAME", &entry.committer_name)
                .env("GIT_COMMITTER_EMAIL", &entry.committer_email)
                .env("GIT_COMMITTER_DATE", &entry.committer_date),
            cancel,
        )
        .await
        .map_err(crate::report::stash_not_renamed)?;
    let Ok(stored) = Oid::from_hex_str(out.stdout_utf8().trim()) else {
        return Err(GitError::Rejected {
            message: "git wrote no commit for the renamed stash".to_string(),
        });
    };
    // No separator: `stash store` takes one commit and no pathspec.
    let store =
        GitCommand::new()
            .cwd(workdir)
            .args(["stash", "store", "-m", message, &stored.to_hex()]);
    executor
        .run(store, cancel)
        .await
        .map_err(crate::report::stash_not_renamed)?;

    let Some(old) = super::placed::find(executor, workdir, oid, cancel).await? else {
        return Ok(stored);
    };
    super::drop(executor, workdir, &old, cancel)
        .await
        .map_err(|failed| crate::report::half_renamed(&was, failed))?;
    Ok(stored)
}

struct StashCommit {
    tree: String,
    parents: Vec<String>,
    author_name: String,
    author_email: String,
    author_date: String,
    committer_name: String,
    committer_email: String,
    committer_date: String,
}

/// The entry's commit, read by its id.
async fn read_entry(
    executor: &GitExecutor,
    workdir: &Path,
    oid: Oid,
    cancel: &CancellationToken,
) -> Result<StashCommit, GitError> {
    const FORMAT: &str = "--format=%T%x00%P%x00%an%x00%ae%x00%aI%x00%cn%x00%ce%x00%cI";
    let hex = oid.to_hex();
    let cmd =
        GitCommand::new()
            .cwd(workdir)
            .args(["log", "-1", FORMAT, "--end-of-options", &hex, "--"]);
    let out = executor.run(cmd, cancel).await?;
    let text = out.stdout_utf8();
    let fields: Vec<&str> = text.trim_end_matches('\n').split('\0').collect();
    let [tree, parents, an, ae, ad, cn, ce, cd] = fields.as_slice() else {
        return Err(GitError::Rejected {
            message: format!("could not read the stash {hex}"),
        });
    };
    Ok(StashCommit {
        tree: (*tree).to_string(),
        parents: parents.split_whitespace().map(str::to_string).collect(),
        author_name: (*an).to_string(),
        author_email: (*ae).to_string(),
        author_date: (*ad).to_string(),
        committer_name: (*cn).to_string(),
        committer_email: (*ce).to_string(),
        committer_date: (*cd).to_string(),
    })
}
