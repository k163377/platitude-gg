//! The four writes that move work onto and off the stash, and the rename
//! git has no command for. The round trip a switch makes *through* the
//! stash is `session::stash_round`.
//!
//! All answer under [`OperationKind::Stash`], so only the id says which
//! press an answer belongs to — an apply pressed just before a pop answers
//! first ([`crate::operation`]).
//!
//! **An entry is named by its commit, and acted on by it as the write
//! runs** (the `stash` module doc): the writes queued ahead of it, and
//! another worktree's or program's on the same list, renumber the entries
//! behind the one they take, so the number the screen showed can name
//! another entry by then.

use super::super::leaving::LeavingRef;
use super::super::stash_round::conflicts_now;
use super::*;
use crate::discards;

/// A write to the stash list.
pub enum StashWrite {
    /// Renames a stash entry — stored again under the new label, old entry
    /// dropped (git has no rename for one — see [`crate::stash::rename`]).
    /// `oid` is the entry the screen chose, `selector` where it stood, the
    /// name a report gives it.
    Rename {
        selector: String,
        oid: Oid,
        message: String,
    },
    /// `git stash push`, over the whole working tree or only `paths`.
    Push {
        message: String,
        options: stash::PushOptions,
        paths: Vec<String>,
    },
    /// `git stash pop` of the entry `oid` (drops the stash on success).
    ///
    /// A restore that conflicts is a success: git keeps the entry, so it
    /// lands where an apply would — the conflicted file rows, and nothing
    /// more said. The exit code cannot tell that from a refusal that did
    /// nothing, so the working tree decides (`conflicts_now`) — only if it
    /// was settled beforehand: git refuses outright onto unmerged paths
    /// (`needs merge`), and the conflicts standing afterwards are the old
    /// ones — read alone, they would turn a pop that did nothing into a
    /// success.
    ///
    /// An entry the pop took from the list goes on the discard record
    /// (`discards::record`); one a conflict left there did not go.
    Pop { oid: Oid },
    /// `git stash apply` of the entry `oid` (keeps the stash). A restore
    /// that conflicts is read the way [`Self::Pop`] reads one.
    Apply { oid: Oid },
    /// `git stash drop` of the entry `oid`; it goes on the discard record
    /// (`discards::record`). Its row leaves the graph at the press, with the
    /// commits only it held (`session::leaving`).
    Drop { oid: Oid },
}

/// The work moved back into the tree off the entry `oid`, taken off the
/// list. An apply leaves the list be: the tree alone.
fn popping(oid: Oid) -> Footprint {
    Footprint::of([Scope::Tree, Scope::StashEntry(oid)])
}

impl StashWrite {
    pub(super) fn plan(self, s: &Arc<RepoSession>) -> Planned {
        match self {
            Self::Rename {
                selector,
                oid,
                message,
            } => Planned::new(
                OperationKind::Stash,
                AfterWrite::Graph,
                Footprint::of([Scope::StashEntry(oid)]),
                task(move |exec, repo, cancel| async move {
                    stash::rename(&exec, &repo.workdir, &selector, oid, &message, &cancel).await
                }),
            ),
            Self::Push {
                message,
                options,
                paths,
            } => Planned::new(
                OperationKind::Stash,
                AfterWrite::Graph,
                // It ends the operation stopped as it puts the work down: the
                // stopped merge's `MERGE_HEAD` goes with it (measured). HEAD
                // stays where it is (`Scope::Operation` alone).
                Footprint::of([Scope::Tree, Scope::Stash, Scope::Operation]),
                task(move |exec, repo, cancel| async move {
                    stash::push(&exec, &repo.workdir, &message, options, &paths, &cancel).await
                }),
            ),
            Self::Pop { oid } => pop(s, oid),
            Self::Apply { oid } => Planned::new(
                OperationKind::Stash,
                AfterWrite::Graph,
                Footprint::of([Scope::Tree]),
                task(move |exec, repo, cancel| async move {
                    // Still listed, or nothing is done (`report::stash_gone`):
                    // git would apply a dropped entry's commit as well.
                    stash::place(&exec, &repo.workdir, oid, &cancel).await?;
                    let settled_first = !conflicts_now(&exec, &repo, &cancel).await?;
                    match stash::apply(&exec, &repo.workdir, oid, &cancel).await {
                        Ok(()) => Ok(()),
                        Err(error) => {
                            if settled_first && conflicts_now(&exec, &repo, &cancel).await? {
                                Ok(())
                            } else {
                                Err(error)
                            }
                        }
                    }
                }),
            ),
            Self::Drop { oid } => drop_entry(s, oid),
        }
    }
}

fn pop(s: &Arc<RepoSession>, oid: Oid) -> Planned {
    let s = Arc::clone(s);
    Planned::new(
        OperationKind::Stash,
        AfterWrite::Graph,
        popping(oid),
        task(move |exec, repo, cancel| async move {
            let placed = stash::place(&exec, &repo.workdir, oid, &cancel).await?;
            let settled_first = !conflicts_now(&exec, &repo, &cancel).await?;
            let before = discards::stash_before(&exec, &repo.workdir, &placed, &cancel).await?;
            match stash::pop(&exec, &repo.workdir, oid, &cancel).await {
                Ok(()) => {
                    let written = discards::record_stash(
                        &exec,
                        &repo.workdir,
                        &repo.git_dir,
                        &before,
                        true,
                        &cancel,
                    )
                    .await;
                    s.recorded(written);
                    Ok(())
                }
                Err(error) => {
                    if settled_first && conflicts_now(&exec, &repo, &cancel).await? {
                        Ok(())
                    } else {
                        Err(error)
                    }
                }
            }
        }),
    )
}

fn drop_entry(s: &Arc<RepoSession>, oid: Oid) -> Planned {
    let leaving = s.resolve_leaving(&[LeavingRef::Stash(oid)]);
    let removes = vec![Removed::Stash(oid)];
    let s = Arc::clone(s);
    Planned::new(
        OperationKind::Stash,
        AfterWrite::Graph,
        Footprint::of([Scope::StashEntry(oid)]),
        task(move |exec, repo, cancel| async move {
            let placed = stash::place(&exec, &repo.workdir, oid, &cancel).await?;
            let before = discards::stash_before(&exec, &repo.workdir, &placed, &cancel).await?;
            stash::drop(&exec, &repo.workdir, &placed, &cancel).await?;
            let written = discards::record_stash(
                &exec,
                &repo.workdir,
                &repo.git_dir,
                &before,
                false,
                &cancel,
            )
            .await;
            s.recorded(written);
            Ok(())
        }),
    )
    .taking(removes, leaving)
}
