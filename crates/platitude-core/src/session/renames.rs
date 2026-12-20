//! Local branches renamed outside between two reads of the refs
//! ([`RefsSnapshot::renamed`]): which names a rename could have left, and how
//! the renames found fold into the ones a snapshot already holds.
//!
//! **A listing can come from inside a rename.** The files store takes the
//! old name away and only then writes the new one, in no one transaction, so
//! for a moment git lists the branch by neither (measured) — for as long as
//! the repository's `reference-transaction` hook runs, where it has one: git
//! runs it for the old name going. Sent out, such a listing ends what stands
//! on the branch — a menu on it closes, its hidden rule is let go —, and the
//! one behind it has a new name with no lost one beside it. So a listing that
//! lost a branch ([`midway`]) is taken again before anything reads it, and
//! again while git is still at a rename ([`underway`]), [`LISTINGS`] at the
//! most; where a branch was deleted, that is one listing for nothing.
//!
//! What this does not catch counts as gone, as a deleted branch does: a
//! rename the last of those listings is still inside of, one the session's
//! first listing is — nothing is held to tell a loss by —, and one the
//! listing behind a write of the session's own is, which is taken at its
//! word (`RepoSession::lost_a_branch`).

use std::collections::HashSet;
use std::path::Path;

use crate::oid::Oid;
use crate::refs::{RefEntry, RefNamespace};
use crate::session::{BranchItem, RefsSnapshot};

/// How many renames a snapshot holds, the newest kept, and how many names
/// one read asks the reflog about: a menu standing on an old name asks for
/// the last few, and both the run and the processes stay bounded whatever a
/// script does to the branches — a name past it counts as gone.
const HELD: usize = 16;

/// How many refs listings one read takes at the most over a rename it may
/// be inside of (module doc). A hook holds the rename for the life of a few
/// processes, as a listing is one: several fit. The end is for a hook that
/// hangs, and for the file of [`underway`] left by a git that was killed.
pub(super) const LISTINGS: usize = 8;

/// The local branches `before` held that `now` does not, and the ones `now`
/// holds that `before` did not — not looked for where none went.
fn gone_and_gained<'a>(
    before: &'a [BranchItem],
    now: &'a [RefEntry],
) -> (Vec<&'a BranchItem>, Vec<&'a RefEntry>) {
    let listed_now: HashSet<&str> = now
        .iter()
        .filter(|r| r.kind == RefNamespace::LocalBranch)
        .map(|r| r.short.as_str())
        .collect();
    let gone: Vec<&BranchItem> = before
        .iter()
        .filter(|b| !listed_now.contains(b.short.as_str()))
        .collect();
    if gone.is_empty() {
        return Default::default();
    }
    let listed_before: HashSet<&str> = before.iter().map(|b| b.short.as_str()).collect();
    let gained = now
        .iter()
        .filter(|r| {
            r.kind == RefNamespace::LocalBranch && !listed_before.contains(r.short.as_str())
        })
        .collect();
    (gone, gained)
}

/// Whether `now` may be a listing from inside a `git branch -m` (module
/// doc): a branch of `before` is gone, and no name gained stands on its
/// commit. A branch deleted reads the same.
pub(super) fn midway(before: &[BranchItem], now: &[RefEntry]) -> bool {
    let (gone, gained) = gone_and_gained(before, now);
    let gained: HashSet<Oid> = gained.into_iter().map(RefEntry::commit_oid).collect();
    gone.iter().any(|b| !gained.contains(&b.oid))
}

/// Whether a git is inside a rename in the repository whose common git
/// folder is `common`: the files store keeps the branch's reflog under a
/// name of its own from before the old name goes, and puts it under the new
/// one as it writes that (pinned by `session_integration::branch_renames`)
/// — the file gone, a git started then finds the new name. A branch that
/// keeps no reflog leaves no such file, nor any word of the rename to find
/// after it ([`crate::branch::renamed_from`]).
pub(super) fn underway(common: &Path) -> bool {
    common.join("logs/refs/.tmp-renamed-log").exists()
}

/// The local branches this listing `now` holds that the held snapshot's
/// `before` did not, each with the ones `before` held on the same commit
/// that `now` does not: the pair a `git branch -m` leaves once it is over —
/// the first [`HELD`] of them. A branch renamed and moved between two reads
/// leaves no such pair, and counts as gone.
pub(super) fn candidates<'a>(
    before: &'a [BranchItem],
    now: &'a [RefEntry],
) -> Vec<(&'a str, Vec<&'a str>)> {
    let (gone, gained) = gone_and_gained(before, now);
    gained
        .into_iter()
        .filter_map(|r| {
            let olds: Vec<&str> = gone
                .iter()
                .filter(|b| b.oid == r.commit_oid())
                .map(|b| b.short.as_str())
                .collect();
            (!olds.is_empty()).then(|| (r.short.as_str(), olds))
        })
        .take(HELD)
        .collect()
}

/// The renames `found` in this read folded into the ones `held` holds: an
/// older entry whose new name was renamed again follows it to the last
/// name, an old name `snapshot` lists again is a branch of its own, and a
/// new name it no longer lists takes its entry with it.
pub(super) fn folded(
    held: &[(crate::Name, crate::Name)],
    found: Vec<(crate::Name, crate::Name)>,
    snapshot: &RefsSnapshot,
) -> Vec<(crate::Name, crate::Name)> {
    let mut out: Vec<(crate::Name, crate::Name)> = held
        .iter()
        .map(|(old, new)| {
            let last = found
                .iter()
                .find(|(from, _)| from == new)
                .map_or_else(|| new.clone(), |(_, to)| to.clone());
            (old.clone(), last)
        })
        .collect();
    out.extend(found);
    out.retain(|(old, new)| {
        snapshot.local_named(old).is_none() && snapshot.local_named(new).is_some()
    });
    if out.len() > HELD {
        out.drain(..out.len() - HELD);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oid::Oid;

    fn oid(byte: u8) -> Oid {
        Oid::from_hex(&[byte; 40]).expect("an oid")
    }

    fn local(short: &str, at: u8) -> BranchItem {
        BranchItem {
            short: short.into(),
            full: format!("refs/heads/{short}").into(),
            oid: oid(at),
            has_remote: false,
            is_head: false,
            upstream: "".into(),
            upstream_gone: "".into(),
            upstream_local: "".into(),
            upstream_here: false,
            upstream_oid: None,
            upstream_drifted: false,
            held_elsewhere: false,
            tracked_by: "".into(),
            counts: crate::AheadBehind::default(),
        }
    }

    fn listing(locals: &[(&str, u8)]) -> RefsSnapshot {
        let mut locals: Vec<BranchItem> = locals.iter().map(|(s, at)| local(s, *at)).collect();
        locals.sort_by(|a, b| a.short.cmp(&b.short));
        RefsSnapshot {
            locals,
            ..RefsSnapshot::default()
        }
    }

    fn pair(old: &str, new: &str) -> (crate::Name, crate::Name) {
        (old.into(), new.into())
    }

    fn listed(short: &str, at: u8, kind: RefNamespace) -> RefEntry {
        RefEntry {
            name: format!("refs/heads/{short}").into(),
            short: short.into(),
            kind,
            target: oid(at),
            peeled: None,
            upstream: None,
            is_head: false,
            created_unix: 0,
            counts: crate::AheadBehind::default(),
            tracks: None,
            merge: None,
        }
    }

    #[test]
    fn only_a_name_gained_on_a_commit_a_lost_name_stood_on_is_asked() {
        let before = [
            local("main", b'1'),
            local("topic", b'2'),
            local("left", b'3'),
        ];
        let now = [
            listed("main", b'1', RefNamespace::LocalBranch),
            listed("topic-two", b'2', RefNamespace::LocalBranch),
            listed("moved", b'4', RefNamespace::LocalBranch),
            listed("origin/topic-two", b'2', RefNamespace::RemoteBranch),
        ];
        assert_eq!(
            candidates(&before, &now),
            vec![("topic-two", vec!["topic"])],
            "a name on another commit is a branch made, not a rename; a remote one is no branch here"
        );
        let unchanged = [
            listed("main", b'1', RefNamespace::LocalBranch),
            listed("topic", b'2', RefNamespace::LocalBranch),
        ];
        assert!(
            candidates(&before[..2], &unchanged).is_empty(),
            "nothing went, nothing is asked"
        );
    }

    #[test]
    fn a_branch_gone_with_no_name_gained_on_its_commit_may_be_one_being_renamed() {
        let before = [local("main", b'1'), local("topic", b'2')];
        let main = listed("main", b'1', RefNamespace::LocalBranch);
        let with = |more: RefEntry| [main.clone(), more];
        assert!(midway(&before, std::slice::from_ref(&main)));
        assert!(
            midway(
                &before,
                &with(listed("other", b'3', RefNamespace::LocalBranch))
            ),
            "a branch made on another commit says nothing of it"
        );
        assert!(!midway(
            &before,
            &with(listed("topic-two", b'2', RefNamespace::LocalBranch))
        ));
        assert!(
            !midway(
                &before,
                &with(listed("topic", b'3', RefNamespace::LocalBranch))
            ),
            "moved, it is still there"
        );
    }

    #[test]
    fn a_rename_of_a_rename_follows_to_the_last_name() {
        let now = listing(&[("main", b'1'), ("three", b'2')]);
        let held = [pair("one", "two")];
        assert_eq!(
            folded(&held, vec![pair("two", "three")], &now),
            vec![pair("one", "three"), pair("two", "three")]
        );
    }

    #[test]
    fn an_old_name_listed_again_or_a_new_name_gone_drops_its_entry() {
        let now = listing(&[("one", b'1'), ("main", b'1')]);
        let held = [pair("one", "two"), pair("left", "gone")];
        assert_eq!(folded(&held, Vec::new(), &now), Vec::new());
    }

    #[test]
    fn the_newest_renames_are_kept_when_there_are_too_many() {
        let names: Vec<String> = (0..HELD + 4).map(|i| format!("b{i:02}")).collect();
        let now = listing(
            &names
                .iter()
                .map(|name| (format!("{name}-new"), b'1'))
                .collect::<Vec<_>>()
                .iter()
                .map(|(name, at)| (name.as_str(), *at))
                .collect::<Vec<_>>(),
        );
        let found: Vec<_> = names
            .iter()
            .map(|name| pair(name, &format!("{name}-new")))
            .collect();
        let kept = folded(&[], found, &now);
        assert_eq!(kept.len(), HELD);
        assert_eq!(kept.first(), Some(&pair("b04", "b04-new")));
    }
}
