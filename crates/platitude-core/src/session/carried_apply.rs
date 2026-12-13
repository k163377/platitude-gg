//! Another worktree's uncommitted work applied here, landing as `git stash
//! apply` lands (デザイン規約 §別の worktree を読む): read off that worktree
//! into a stash nothing names ([`discards::stash_of_work`]) and applied by
//! git's own apply, which this end never imitates. That worktree is only
//! read.
//!
//! The landing is what is decided, not the means (user decision — ask
//! before changing): applied cleanly, the files join this tree's
//! uncommitted work, what was staged there unstaged here except files newly
//! added, which stay added, and untracked files untracked; a different HEAD
//! still applies, three-way. Where both changed the same lines the file
//! lands conflicted, which is no failure. Where this tree's own work is in
//! the way (a file changed here that they change, a file deleted here that
//! the merge writes, a file — untracked or ignored — where they add one or
//! where the merge writes one the index here has none of), nothing is
//! written (user decision — ask before changing); what the merge writes is
//! read first, as for a stash entry's
//! apply (`session::apply_forecast`). Nothing is written there either and
//! no STASHES entry is made: that worktree still holding its work is what
//! the entry `stash apply` keeps would be, so trying again is a discard
//! here and another press.
//!
//! What git turns down, and what this end finds in the way before git
//! runs, is a report for the notice bar (`report::carried_refused` /
//! `withheld_about`), not a failure for the command log to raise — the
//! command log does not open (user decision — ask before changing).

use std::collections::HashSet;

use super::apply_forecast::{self, Lift};
use super::stash_round::{index_tree, landing_on};
use super::*;
use crate::discards;
use crate::status::StatusItem;

/// The write (`writes::ElsewhereWrite::ApplyCarried`): refused before git where the work cannot be read whole or a
/// file here stands where one of its untracked files goes — git applies the
/// tracked changes before it finds that, and leaves them (`could not restore
/// untracked files from stash`, measured on 2.55;
/// `git_leaves_the_tracked_half_applied`) — then `git stash apply` of the
/// rest, whose conflicts are a landing as an apply's are
/// (`writes::StashWrite::Apply`), and the untracked files only once that
/// has landed: git's own apply puts them in after turning the rest down too
/// (`do_apply_stash` jumps to `restore_untracked` when its merge fails).
/// So a refusal over work here in the way, or over an untracked file where
/// an added one goes, writes no tracked change (exit 1 up to 2.55, as a
/// conflicted landing, told apart by `stash_round::landing_on`) yet would write the
/// untracked files. Only the failures before the merge return without them:
/// the index refresh (an unmerged index, or another git's lock, which
/// 2.43.0 and 2.43.1 report with exit 1 and no words) and a merge standing
/// here. A change that overlaps only what is staged here goes through as a
/// three-way merge and leaves the index as it is.
///
/// Three rare, hand-made shapes are left as git's own apply leaves them
/// (user decision — ask before changing). Where a file added or changed
/// there stands as a folder in that working tree and is missing here, the
/// tracked part makes the file and `checkout-index` (128) then has nowhere
/// to put the untracked file under the folder; and from a case-sensitive
/// filesystem to a case-insensitive one. Both leave the tracked part
/// applied, with git's words as the failure. Where a tracked `d/f` was
/// removed there for an untracked file `d`, the folder `d/` here is refused
/// before git, which would empty it in the merge and go through.
pub(super) async fn apply_work(
    exec: &GitExecutor,
    repo: &RepoInfo,
    there: &str,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let name = joins::shown_name(there);
    let unread =
        |message: String| report::withheld_about(report::ReportKind::CarriedUnread, &name, message);
    let Some(git_dir) = discards::worktree_at(exec, there, cancel).await? else {
        return Err(unread(format!("no worktree stands at '{there}'")));
    };
    let at = Path::new(there);
    let status = status::load(exec, at, cancel).await?;
    let mut tracked = Vec::new();
    let mut untracked = Vec::new();
    for item in &status.items {
        match item {
            status::StatusItem::Tracked {
                path, orig_path, ..
            } => {
                tracked.push(path.clone());
                tracked.extend(orig_path.iter().cloned());
            }
            status::StatusItem::Unmerged { path, .. } => {
                return Err(unread(format!("'{path}' is unmerged in '{there}'")));
            }
            // A repository of its own inside the tree: a stash leaves it
            // where it is, as a discard does (`discard_record::copy_of_choices`).
            status::StatusItem::Untracked { path } if path.ends_with('/') => {}
            status::StatusItem::Untracked { path } => untracked.push(path.clone()),
        }
    }
    tracked.sort();
    tracked.dedup();
    if let Some(path) = untracked
        .iter()
        .find(|path| !discards::lies_free(&repo.workdir, path.as_bytes()))
    {
        return Err(report::withheld_about(
            report::ReportKind::CarriedFileInTheWay,
            &name,
            format!("'{path}' already stands here"),
        ));
    }
    let Some(stash) =
        discards::stash_of_work(exec, at, Path::new(&git_dir), &tracked, &untracked, cancel)
            .await?
    else {
        return Err(unread(format!("'{there}' has no commit yet")));
    };
    if !stash.not_copied.is_empty() {
        return Err(unread(format!(
            "git would not take {} in '{there}'",
            stash.not_copied.join(", ")
        )));
    }
    let lifted = read_here(exec, repo, &name, stash.commit, cancel).await?;
    // Exit 1 is a conflicted apply, and up to 2.55 a refusal too (from 2.56
    // a refusal exits 128), as for `stash apply` of an entry (`stash::apply`);
    // the index tells them apart (`stash_round::landing_on`: it moved under a
    // landing, a recorded resolution's too), and a refusal's words keep an
    // exit 1 row a failure. `--no-index`: what was staged there lands
    // unstaged here whatever `stash.index` says.
    let cmd = GitCommand::new()
        .cwd(&repo.workdir)
        .answers_by_code(1)
        .except_when_it_says(crate::relied_messages::CARRIED_TURNED_DOWN)
        .args(["stash", "apply", "--no-index"])
        .arg(lifted.applied.to_hex());
    let command = cmd.describe();
    let out = exec.run_unchecked(cmd, cancel).await?;
    if out.code != 0 && landing_on(exec, repo, lifted.onto, cancel).await?.is_none() {
        return Err(report::carried_refused(&name, command, &out));
    }
    if let Some(files) = lifted.files {
        // Written over nothing, then left in the index as the merge leaves
        // them: a file they add staged, as git's apply leaves a new file
        // (`unstage_changes_unless_new`), a change to one deleted here
        // unmerged.
        discards::put_untracked(exec, &repo.workdir, &repo.git_dir, &files, &[], cancel).await?;
        let placed: HashSet<Vec<u8>> = lifted.paths.iter().cloned().collect();
        let unmerged: HashSet<&[u8]> = lifted.unmerged.iter().map(|(p, _)| p.as_slice()).collect();
        let added: Vec<Vec<u8>> = lifted
            .paths
            .iter()
            .filter(|path| !unmerged.contains(path.as_slice()))
            .cloned()
            .collect();
        apply_forecast::stage_added(exec, &repo.workdir, lifted.result, &added, cancel).await?;
        apply_forecast::mark_unmerged(exec, &repo.workdir, &lifted.unmerged, &placed, cancel)
            .await?;
    }
    if let Some(tree) = &stash.untracked {
        discards::put_untracked(exec, &repo.workdir, &repo.git_dir, tree, &[], cancel).await?;
    }
    Ok(())
}

/// The apply of `commit` here read before anything is written
/// (`session::apply_forecast`), and taken apart for it — or the refusal,
/// where this tree's own work is in the way or what the merge writes cannot
/// be worked out: unmerged paths here as it was pressed, whatever settles
/// them after; a read git turns down — another git's lock on the index —,
/// in its words; a file deleted here that the merge writes; anything
/// standing where it writes a file the index has none of; the index
/// changing while it was read.
async fn read_here(
    exec: &GitExecutor,
    repo: &RepoInfo,
    name: &str,
    commit: Oid,
    cancel: &CancellationToken,
) -> Result<Here, GitError> {
    let here = status::load(exec, &repo.workdir, cancel).await?;
    let unmerged: Vec<String> = here
        .items
        .iter()
        .filter(|item| matches!(item, StatusItem::Unmerged { .. }))
        .map(|item| item.path().to_string())
        .collect();
    if !unmerged.is_empty() {
        return Err(report::carried_over_conflicts(name, &unmerged));
    }
    let onto = match index_tree(exec, repo, cancel).await {
        Ok(tree) => tree,
        Err(failed) => return Err(report::carried_refused_by(name, failed)),
    };
    let reading = apply_forecast::forecast(exec, &repo.workdir, commit, onto, cancel).await?;
    let deleted = apply_forecast::deleted_under(&here.items, &reading);
    if !deleted.is_empty() {
        return Err(report::withheld_about(
            report::ReportKind::CarriedInTheWay,
            name,
            format!(
                "{} deleted here, and the apply writes it",
                deleted.join(", ")
            ),
        ));
    }
    let lifted = match apply_forecast::lift(exec, repo, commit, onto, &reading, cancel).await? {
        Lift::Apart(lifted) => lifted,
        Lift::OverIgnored(paths) => return Err(report::carried_over_ignored(name, &paths)),
    };
    if let Some(path) = lifted
        .paths
        .iter()
        .chain(&lifted.through_git)
        .find(|path| !discards::lies_free(&repo.workdir, path))
    {
        return Err(report::withheld_about(
            report::ReportKind::CarriedFileInTheWay,
            name,
            format!("'{}' already stands here", String::from_utf8_lossy(path)),
        ));
    }
    match index_tree(exec, repo, cancel).await {
        Ok(now) if now == onto => {}
        Ok(_) => return Err(report::carried_index_changed(name)),
        Err(failed) => return Err(report::carried_refused_by(name, failed)),
    }
    Ok(Here {
        onto,
        result: reading.result,
        applied: lifted.applied,
        files: lifted.files,
        paths: lifted.paths,
        unmerged: lifted.unmerged,
    })
}

/// [`read_here`]'s answer: the index read onto, what git applies, and what
/// goes in apart once it landed (`apply_forecast::Lifted`).
struct Here {
    onto: Oid,
    /// The tree the merge of the whole commit leaves.
    result: Oid,
    applied: Oid,
    files: Option<Oid>,
    paths: Vec<Vec<u8>>,
    unmerged: Vec<(Vec<u8>, Vec<Vec<u8>>)>,
}
