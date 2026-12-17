//! What destructive operations took away, listed for the repository as one
//! log read off git's own reflogs and Platitude GG's own record, and how
//! each is brought back — the feature's entry. A restore only adds: a name
//! stood up again or the work applied again, never a ref moved (no Undo /
//! Redo, 破棄記録仕様.md — user decision). Written by `record` and `copy`
//! (`session::discard_record` places them round each write), read by
//! `read` (`moves`, `lost`, `records`, `entries`), brought back by
//! `restore`; on screen as `RepoPage`'s discard log (`RecoverPane`,
//! `RecoverBand`, the provisional rows of `session::shown_discard`).
//!
//! **Listed, of Platitude GG's own writes**: a local branch deleted
//! (`Delete both`'s local half included) or moved off its tip — reset
//! (`--soft` / `--mixed` / `--hard`), `Move <branch> to <remote branch>`
//! (`update-ref` / `switch --force-create`), history rewritten (rebase, squash, drop, reword, reorder), amend, a pull
//! that rebases; a remote branch deleted (its row, `push --delete` from the
//! local row, `Delete both`, a remote branch replaced, the delete-and-make
//! after a rename here) or force-pushed; a worktree removed; a stash
//! dropped, or popped where its entry went; a tag deleted here or on a
//! remote, or force-pushed there; uncommitted work discarded (files, hunks,
//! lines), untracked files deleted, the work `reset --hard` threw away; the
//! commits a detached HEAD left behind when it switched to a branch; a
//! remote removed — its settings, and the upstreams, push remotes and
//! origin marks naming it; not its remote-tracking refs, the remote as the
//! last fetch saw it, which a fetch reads again (`removed_remote`).
//!
//! **Not listed**: what no explicit discard took — fetch's changes (a
//! remote-tracking ref pruned, someone else's force push taken in, a tag
//! `fetch.pruneTags` removed); an operation's own work on its way (a merge,
//! rebase, cherry-pick or revert stopped part-way, the side of a conflict
//! not taken); settings changed — a remote's URL or origin mark, an
//! upstream (the upstream a branch delete took comes back with the branch);
//! a staged version unstaged over a different working-tree one; what
//! Platitude GG never runs (`branch -M` over a branch, `stash clear`,
//! `tag -f`, `worktree remove --force` …). Other tools' operations are not
//! required: what git's own reflogs hold is listed whoever made it, but git
//! deletes a branch's reflog with the branch, so another tool's delete is
//! listed only where it wrote it into HEAD's reflog.
//!
//! - **The reflogs**: every local branch's, and every worktree's HEAD —
//!   a reset, an amend, a rebase, a branch set by hand, a detached HEAD
//!   left behind, and the deletes another tool wrote into HEAD's reflog
//!   (`moves`). HEAD's reflog keeps what a branch's own lost with the
//!   branch: a branch deleted and made again starts a fresh reflog.
//! - **"Took away"** is whether the old tip is an ancestor of the new, and
//!   only a move that left commits no ref reaches is listed: both are
//!   answered off one walk of the commits the reflogs name that HEAD, the
//!   branches, the remote-tracking branches, the tags, the stash and the
//!   other worktrees' detached HEADs do not reach (`lost`).
//! - **The record** ([`RECORD_REF`]): what git keeps no line for — copies
//!   of uncommitted work thrown away, stashes dropped, names deleted,
//!   worktrees and remotes removed, remote tips overwritten (`record` writes
//!   it, `records` reads it).
//!
//! A handful of git processes whatever the repository holds — the listing,
//! the names taken, the stash list, one walk of every reflog, the walk of
//! what they reach, the record, which tips are here — and one more for each
//! worktree a copy goes back into. The read of the newest part alone
//! (`read_since`) asks the reflogs for their newest lines instead, again
//! where those do not reach back far enough, and a few refs for one line
//! more (`read::recent_reflogs`).

mod copy;
mod entries;
mod lost;
mod moves;
mod read;
mod record;
mod records;
mod removed_remote;
mod restore;
mod staged;

pub use copy::{
    Copied, CopyOf, CopyOperation, EntryApart, WorkStash, copy_work, entry_apart, put_untracked,
    record_copy, recorded_whole, stash_of_work, untracked_of,
};
pub(crate) use entries::folder_of;
pub use read::{read_repo, read_since};
pub use record::{
    BranchBefore, RemoteTip, StashBefore, TagBefore, branch_before, commit_of,
    record_branch_delete, record_force_push, record_moves, record_remote_delete, record_restored,
    record_stash, record_tag_delete, record_tag_force_push, record_worktree_remove, stash_before,
    tag_before,
};
pub use removed_remote::{RemovedRemote, record_remote_remove, remote_before};
pub use restore::{Restored, restore};
pub(crate) use restore::{lies_free, os_part, worktree_at};
pub use staged::{StagedOnto, staged_onto};

use crate::oid::Oid;

/// What took something away, read off the reflog's message or the
/// record's `Operation:`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscardKind {
    /// `reset` — and, from the record, the work a `reset --hard` threw away
    /// with the commits, or alone where it took none.
    Reset,
    /// `commit --amend`.
    Amend,
    /// A rebase, interactive or not, and the rebase a pull runs — one entry
    /// for the branches a rebase moved together, as a person's own
    /// `rebase.updateRefs` does; no rebase of the app's asks for it
    /// (`integrate::RebaseOptions`).
    Rebase,
    /// The branch set somewhere by hand (`branch --force`,
    /// `switch --force-create`, `update-ref` with its reflog line —
    /// Platitude GG's `Move <branch> to <remote branch>`).
    Moved,
    /// A worktree left a detached HEAD.
    LeftDetached,
    /// A branch deleted: by Platitude GG (the record, its remote side too
    /// where both went), or by another tool that wrote it into HEAD's reflog
    /// (`delete_branch: <name> <upstream> [<tip>]`).
    Deleted,
    /// Uncommitted work thrown away: whole files, hunks or lines.
    Discarded,
    /// Untracked files deleted.
    DeletedUntracked,
    /// A stash dropped.
    DroppedStash,
    /// A stash popped: its entry went from the list as it was applied.
    PoppedStash,
    /// A tag deleted, here or on a remote too.
    DeletedTag,
    /// A worktree removed.
    RemovedWorktree,
    /// A branch deleted on a remote only.
    DeletedRemoteBranch,
    /// A tag deleted on a remote only.
    DeletedRemoteTag,
    /// A remote branch's tip pushed over.
    ForcePushed,
    /// A remote's tag pushed over.
    ForcePushedTag,
    /// A remote removed: its settings, and what named it here.
    RemovedRemote,
}

/// The ref whose reflog holds Platitude GG's own records: outside
/// `refs/heads`, one for the repository — every worktree shares it, and it
/// takes lines while HEAD is detached or unborn. Its reflog is made by
/// `update-ref --create-reflog`: `core.logAllRefUpdates=true` makes one only
/// for `refs/heads`, `refs/remotes`, `refs/notes` and HEAD (git-config(1)).
/// Each line's value is the record — for thrown-away work the stash-shaped
/// copy itself, for the rest a commit on what was taken carrying what to put
/// back in its trailers (`record`). Its newest value shows in other tools'
/// `git log --all` and goes out with `push --mirror` and `bundle --all` — a
/// copy being the thrown-away work itself.
pub const RECORD_REF: &str = "refs/pgg/discards";

/// What the record's `Worktree:` names the main worktree by: no
/// name git gives a linked one under `$GIT_DIR/worktrees/` — those are a
/// folder's name, and a linked worktree may well sit in a folder `main`.
const MAIN_WORKTREE: &str = ".";

/// One thing an entry brings back, and as what (`restore`). Names are the
/// ones the restore would take now, decided as the list is read: the old one
/// where it is free, else with `-pgg-restored` (and `-1`, `-2` …) after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Restore {
    /// A branch `name` at `tip`, measured against `upstream` where the
    /// record kept one.
    Branch {
        name: String,
        tip: Oid,
        upstream: Option<crate::remote::RemoteBranch>,
    },
    /// A tag `name` on `object` (an annotated tag's object comes back as
    /// the same tag).
    Tag { name: String, object: Oid },
    /// A worktree at `path`, on `branch` or detached at `head`.
    Worktree {
        path: String,
        branch: Option<String>,
        head: Oid,
    },
    /// The stash entry `commit` put back in the list as `message`.
    Stash { commit: Oid, message: String },
    /// The copy `copy` of thrown-away work put back into the worktree at
    /// `path`: as it was staged where that goes, unstaged where only that
    /// goes, else as a stash entry (`restore`). `git_dir` is that worktree's git
    /// directory as a session opened there names it — the write order the
    /// restore waits its turn in — empty where the worktree is gone.
    Changes {
        copy: Oid,
        path: String,
        git_dir: String,
    },
    /// The remote put back under its own name — refused where one of that
    /// name stands — with what named it where nothing has taken the place
    /// since; its refs are a fetch's to read (`removed_remote`).
    Remote(RemovedRemote),
}

/// How a part's tip draws on the graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// A commit, ringed dashed.
    Commit,
    /// A copy of thrown-away work, as the uncommitted row it was.
    Uncommitted,
    /// A dropped stash, as the stash it was.
    Stash,
    /// Nothing: no commit this repository has (a remote's tag never
    /// fetched, a commit gc took) — its restore git's to refuse — or none
    /// kept at all (a removed remote, `removed_remote`). No walk draws it.
    Absent,
}

/// Where a stash-shaped commit draws when its own base is a commit
/// Platitude GG made for it (`Stands-on:`, `copy`): the commit `made` — what a
/// discard left, which draws no row — and the commit `on` it was made on,
/// which the stash's row draws on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Stands {
    pub made: Oid,
    pub on: Oid,
}

impl Stands {
    /// Read off a stash-shaped commit's parents and its `Stands-on:`
    /// trailer; none where it names no commit or its base is HEAD itself.
    pub fn of(parents: &[Oid], stands_on: &str) -> Option<Self> {
        let on = Oid::from_hex_str(stands_on.trim()).ok()?;
        let made = *parents.first()?;
        (made != on).then_some(Self { made, on })
    }
}

/// One part of an entry: what one restore brings back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub restore: Restore,
    /// Where it stands on the graph: a branch's old tip, the copy, the
    /// stash, the commit a name or a worktree stood on.
    pub tip: Oid,
    pub look: Look,
    /// The commits only `tip` reaches, the tip first (`Walked::only_from`);
    /// empty where it is still reached (a merged branch, a tag's commit). A
    /// copy and a stash are their own one.
    pub lost: Vec<Oid>,
    /// How many paths a copy or a stash holds; 0 otherwise.
    pub files: u32,
    /// Paths thrown away without a copy (`Not-copied:`, `copy`), which the
    /// restore does not bring back.
    pub not_copied: Vec<String>,
    /// The remote it was taken from — a remote's branch or tag, deleted or
    /// pushed over — which the restore stands here; empty otherwise.
    pub remote: String,
    /// The record line it was read from, and its number there — what the
    /// note a restore leaves names (`record::record_restored`). `None` for
    /// a part git's own reflog gives: the branch a restore puts at the old
    /// tip reaches it, and the move is no longer listed.
    pub record: Option<(Oid, usize)>,
    /// For a copy whose base is a commit made for it: where its row draws.
    pub stands: Option<Stands>,
}

impl Part {
    /// Where the graph walks from to draw it: its tip — none for a removed
    /// remote, which keeps no commit of the remote's (`removed_remote`), so
    /// the log draws nothing for it and its restore waits for no walk.
    pub fn drawn_tip(&self) -> Option<Oid> {
        match &self.restore {
            Restore::Remote(_) => None,
            _ => Some(self.tip),
        }
    }

    /// The remote a restore of this part puts back as settings alone: what
    /// it carries now is a fetch's to read, and whether it is still there
    /// at all.
    pub fn fetched_after(&self) -> Option<&str> {
        match &self.restore {
            Restore::Remote(remote) => Some(&remote.name),
            _ => None,
        }
    }
}

/// One operation that took something away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discard {
    pub kind: DiscardKind,
    /// What it happened to: the branch, the tag, the worktree's folder
    /// (and a detached HEAD's), the stash's message; for thrown-away work
    /// the branch it was on, empty while detached.
    pub name: String,
    /// The remote it reached, for what went from a remote; empty otherwise.
    pub remote: String,
    /// The worktree it happened in when that is not the one this
    /// session reads from; empty otherwise (a branch is every worktree's).
    pub worktree: String,
    /// Where that worktree is; empty where `worktree` is.
    pub worktree_path: String,
    /// When it happened, epoch seconds: the line git or the record wrote.
    pub at: i64,
    /// What it brings back, one part each; never empty. More than one for
    /// a `reset --hard` that threw work away with the commits, a delete
    /// that reached a remote holding another tip, and the branches one
    /// rebase moved.
    pub parts: Vec<Part>,
}

impl Discard {
    /// The commits every part would bring back — what the graph draws for
    /// the entry.
    pub fn lost(&self) -> Vec<Oid> {
        let mut seen = std::collections::HashSet::new();
        self.parts
            .iter()
            .flat_map(|part| part.lost.iter().copied())
            .filter(|oid| seen.insert(*oid))
            .collect()
    }

    /// Whether a part can be brought back alone. Not the branches one
    /// rebase moved: they went together and come back together (user
    /// decision — ask before changing), and a commit of theirs alone is a
    /// cherry-pick off the entry's provisional rows.
    pub fn restores_by_part(&self) -> bool {
        self.parts.len() > 1 && self.kind != DiscardKind::Rebase
    }
}

/// The name a restore takes: `name` while no `taken` one has it, else the
/// first free one of [`suffixed`].
pub fn free_name(name: &str, taken: &impl Fn(&str) -> bool) -> String {
    if taken(name) {
        suffixed(name, taken)
    } else {
        name.to_string()
    }
}

/// `<name>-pgg-restored`, then `-1`, `-2` … after it, the first no `taken`
/// one has — where a thing had no name of its own, the start (a
/// detached HEAD's commits as `detached-pgg-restored`).
pub fn suffixed(name: &str, taken: &impl Fn(&str) -> bool) -> String {
    let base = format!("{name}-pgg-restored");
    if !taken(&base) {
        return base;
    }
    (1..)
        .map(|n| format!("{base}-{n}"))
        .find(|candidate| !taken(candidate))
        .unwrap_or(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_free_name_is_kept_and_a_taken_one_gets_the_suffix_then_a_count() {
        let taken = |set: &'static [&'static str]| move |name: &str| set.contains(&name);
        assert_eq!(free_name("spike", &taken(&[])), "spike");
        assert_eq!(free_name("main", &taken(&["main"])), "main-pgg-restored");
        assert_eq!(
            free_name(
                "main",
                &taken(&["main", "main-pgg-restored", "main-pgg-restored-1"])
            ),
            "main-pgg-restored-2"
        );
        assert_eq!(suffixed("detached", &taken(&[])), "detached-pgg-restored");
    }

    fn entry(kind: DiscardKind, branches: &[&str]) -> Discard {
        let tip = Oid::from_hex_str(&"1".repeat(40)).unwrap();
        let parts = branches
            .iter()
            .map(|name| Part {
                restore: Restore::Branch {
                    name: (*name).to_string(),
                    tip,
                    upstream: None,
                },
                tip,
                look: Look::Commit,
                lost: Vec::new(),
                files: 0,
                not_copied: Vec::new(),
                remote: String::new(),
                record: None,
                stands: None,
            })
            .collect();
        Discard {
            kind,
            name: branches.join(", "),
            remote: String::new(),
            worktree: String::new(),
            worktree_path: String::new(),
            at: 0,
            parts,
        }
    }

    #[test]
    fn the_branches_one_rebase_moved_come_back_together_and_other_parts_alone() {
        assert!(!entry(DiscardKind::Rebase, &["stack/base", "stack/top"]).restores_by_part());
        assert!(entry(DiscardKind::Deleted, &["topic", "origin-topic"]).restores_by_part());
        assert!(!entry(DiscardKind::Deleted, &["topic"]).restores_by_part());
    }
}
