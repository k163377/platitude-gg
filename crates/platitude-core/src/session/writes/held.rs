//! A ref as it stands when a write that names it takes its turn
//! ([`ref_now`]), and the check a write named by a row makes against the
//! commit that row showed ([`holds_to`]).
//!
//! A press on a ref's row shows a commit and names a ref. Where git takes
//! the commit, the write hands it the object; where git takes only the name
//! — a delete, a merge's conflict labels — it would act on whatever the
//! name holds by then: a write queued ahead of it, a fetch, a terminal. So
//! the ref is read as the write's turn comes, the last read before git but
//! for where a merge finds HEAD (`head::AsPressed`). A delete is refused
//! with nothing touched where the name has left the row's commit
//! (`ReportKind::BranchMoved` / `BranchGone`, a tag's likewise), as a write
//! on HEAD holds to where its press saw HEAD (`head::HeadSeen`); a merge is
//! handed the row's commit in the name's place (`history::merge_target`).
//!
//! What is left is the stretch between this read and git's own:
//! `branch --delete`, `tag --delete` and `merge` take no old value.
//! `update-ref -d <ref> <old>` does, but asks nothing a branch's delete
//! asks — whether it is merged, whether a worktree has it out — and leaves
//! the branch's section in the config, all of which the app would then have
//! to see to itself; and the log would show another command than the row's
//! chip.

use super::*;

/// A ref as it stands now ([`ref_now`]).
pub(in crate::session) struct RefNow {
    pub(in crate::session) space: refs::RefNamespace,
    /// As a row spells it.
    pub(in crate::session) shown: String,
    /// The shortest name git reads as this ref alone (`%(refname:short)`:
    /// `heads/release` while a tag shares `release`); empty where it is not
    /// here.
    pub(in crate::session) short: String,
    /// The commit it stands on, peeled as a row's listing peels it
    /// (`refs::RefEntry::commit_oid`); `None` where it is not here.
    pub(in crate::session) at: Option<Oid>,
}

/// The ref `full` read now; `None` for a name outside the namespaces a row
/// draws.
pub(in crate::session) async fn ref_now(
    exec: &GitExecutor,
    repo: &RepoInfo,
    full: &str,
    cancel: &CancellationToken,
) -> Result<Option<RefNow>, GitError> {
    let Some((space, shown)) = refs::RefNamespace::of(full) else {
        return Ok(None);
    };
    // A full name starts `refs/`, so no `--end-of-options`; the pattern
    // also matches refs under it as a folder, which the name is not.
    let cmd = GitCommand::new()
        .cwd(&repo.workdir)
        .args([
            "for-each-ref",
            "--format=%(refname)%00%(refname:short)%00%(objectname)%00%(*objectname)",
        ])
        .arg(full);
    let out = exec.run(cmd, cancel).await?;
    let listed = out.stdout_utf8();
    let standing = listed.lines().find_map(|line| {
        let mut fields = line.split('\0');
        let (name, short, target, peeled) = (
            fields.next()?,
            fields.next()?,
            fields.next()?,
            fields.next()?,
        );
        let at = if peeled.is_empty() { target } else { peeled };
        (name == full).then(|| (short.to_string(), Oid::from_hex_str(at).ok()))
    });
    let (short, at) = standing.unwrap_or_default();
    Ok(Some(RefNow {
        space,
        shown: shown.to_string(),
        short,
        at,
    }))
}

/// Refuses the write before git runs anything where the ref `full` no
/// longer stands on `at`, the commit its row showed: moved
/// (`report::ref_moved`), or gone (`report::ref_gone`).
pub(super) async fn holds_to(
    exec: &GitExecutor,
    repo: &RepoInfo,
    full: &str,
    at: Oid,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    match ref_now(exec, repo, full, cancel).await? {
        Some(now) if now.at == Some(at) => Ok(()),
        Some(now) => {
            let tag = now.space == refs::RefNamespace::Tag;
            Err(match now.at {
                Some(_) => report::ref_moved(tag, &now.shown),
                None => report::ref_gone(tag, &now.shown),
            })
        }
        None => Err(report::ref_gone(false, full)),
    }
}
