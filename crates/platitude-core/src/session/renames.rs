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
//! one behind it has a new name with no lost one beside it. So a branch a
//! listing lost is accounted for ([`Lost::told`]) — by the reflog of the name
//! it was renamed to, or as one a write of the session's own took —, and a
//! listing that lost any other is taken again before anything reads it, and
//! again while git is still at a rename ([`underway`]), [`LISTINGS`] at the
//! most; where a branch was deleted, that is one listing for nothing.
//!
//! **HEAD follows last.** git points HEAD at the new name once that is
//! written (from 2.46 on it runs the hook for that move too): until then
//! HEAD names a branch that is gone, as in a repository with no commits, and
//! git answers as there — every file added, no history to walk (measured).
//! So a listing that has the rename of HEAD's branch and marks none as
//! HEAD's is taken again as well ([`names_head`]), and a status that finds
//! HEAD on no commit where no read had so far is read again behind the refs
//! read that waits the rename out (`RepoSession::publish_status`).
//!
//! What this does not catch counts as gone, as a deleted branch does, and
//! HEAD on one as without a commit: a rename the last of those listings is
//! still inside of — for a branch with no reflog, or renamed over another,
//! the second one, nothing saying that git is at its rename —, and one the
//! session's first listing is: nothing is held to tell a loss by. The walk
//! the opening sends out beside that listing may be inside one too; the
//! listing that has HEAD on a commit has it walked again
//! (`RepoSession::publish_refs`).

use std::collections::HashSet;
use std::path::Path;

use crate::refs::{HeadState, RefEntry, RefNamespace};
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

/// What a listing lost of the local branches held before it ([`lost`]).
pub(super) struct Lost<'a> {
    /// The ones it no longer has.
    gone: Vec<&'a BranchItem>,
    /// The ones it has that were not held.
    gained: Vec<&'a RefEntry>,
}

/// What `now` lost of the branches `before` held; `None` where none went,
/// and nothing more is looked for.
pub(super) fn lost<'a>(before: &'a [BranchItem], now: &'a [RefEntry]) -> Option<Lost<'a>> {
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
        return None;
    }
    let listed_before: HashSet<&str> = before.iter().map(|b| b.short.as_str()).collect();
    let gained = now
        .iter()
        .filter(|r| {
            r.kind == RefNamespace::LocalBranch && !listed_before.contains(r.short.as_str())
        })
        .collect();
    Some(Lost { gone, gained })
}

impl<'a> Lost<'a> {
    /// The branches gained, each with the ones that went from its commit:
    /// the pair a `git branch -m` leaves once it is over — the first
    /// [`HELD`] of them. A branch renamed and moved between two reads leaves
    /// no such pair, and counts as gone.
    pub(super) fn candidates(&self) -> Vec<(&'a str, Vec<&'a str>)> {
        self.gained
            .iter()
            .filter_map(|r| {
                let olds: Vec<&str> = self
                    .gone
                    .iter()
                    .filter(|b| b.oid == r.commit_oid())
                    .map(|b| b.short.as_str())
                    .collect();
                (!olds.is_empty()).then(|| (r.short.as_str(), olds))
            })
            .take(HELD)
            .collect()
    }

    /// Whether every branch that went is accounted for: `renamed` says what
    /// it is called now, or a write of the session's own took it (`taken`).
    /// One that is not was deleted outside, or is midway of its rename
    /// (module doc) — whatever was gained on its commit, which may be
    /// another's new name or a branch made there.
    pub(super) fn told(
        &self,
        renamed: &[(crate::Name, crate::Name)],
        taken: &[crate::Name],
    ) -> bool {
        self.gone.iter().all(|gone| {
            renamed.iter().any(|(old, _)| *old == gone.short) || taken.contains(&gone.short)
        })
    }
}

/// Whether a git is inside a rename in the repository whose common git
/// folder is `common`: the files store parks the branch's reflog under a
/// name of its own before the old name goes, and gives it the new one just
/// before it writes that (measured; pinned by
/// `session_integration::branch_renames`). In between the file is gone and
/// the new name not there yet, for less than a git asked for then takes to
/// reach the refs. A branch with no reflog parks nothing, though its rename
/// is written into the new name's where git keeps reflogs.
pub(super) fn underway(common: &Path) -> bool {
    common.join("logs/refs/.tmp-renamed-log").exists()
}

/// Whether HEAD is on a branch `renamed` says was renamed, by either name.
/// Beside a listing that marks no branch as HEAD's, the listing is from
/// before git moved HEAD to the new name: HEAD is still on the old one, or
/// has moved between the two reads.
pub(super) fn names_head(renamed: &[(crate::Name, crate::Name)], head: &HeadState) -> bool {
    head.branch.as_deref().is_some_and(|on| {
        renamed
            .iter()
            .any(|(old, new)| old.as_str() == on || new.as_str() == on)
    })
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
        let lost_of = |now| lost(&before, now).expect("two went");
        assert_eq!(
            lost_of(&now).candidates(),
            vec![("topic-two", vec!["topic"])],
            "a name on another commit is a branch made, not a rename; a remote one is no branch here"
        );
        let unchanged = [
            listed("main", b'1', RefNamespace::LocalBranch),
            listed("topic", b'2', RefNamespace::LocalBranch),
        ];
        assert!(
            lost(&before[..2], &unchanged).is_none(),
            "nothing went, nothing is asked"
        );
    }

    #[test]
    fn a_branch_gone_is_accounted_for_by_its_new_name_or_by_a_write_that_took_it() {
        let before = [
            local("main", b'1'),
            local("topic", b'2'),
            local("other", b'2'),
        ];
        let now = [
            listed("main", b'1', RefNamespace::LocalBranch),
            listed("other-two", b'2', RefNamespace::LocalBranch),
        ];
        let lost = lost(&before, &now).expect("two went");
        let other = [pair("other", "other-two")];
        assert!(
            !lost.told(&other, &[]),
            "a name gained on its commit is another's"
        );
        assert!(lost.told(&other, &["topic".into()]));
        assert!(lost.told(&[pair("topic", "three"), pair("other", "other-two")], &[]));
        assert!(!lost.told(&[], &["topic".into()]));
    }

    #[test]
    fn a_rename_names_head_by_either_name_and_no_other_place() {
        let renamed = [pair("topic", "topic-two")];
        let on = |branch: Option<&str>, at: Option<u8>| {
            names_head(
                &renamed,
                &HeadState::of(branch.map(str::to_string), at.map(oid)),
            )
        };
        assert!(on(Some("topic"), None), "not moved yet");
        assert!(on(Some("topic-two"), Some(b'2')), "moved since the listing");
        assert!(
            !on(Some("fresh"), None),
            "an orphan begun beside the rename"
        );
        assert!(!on(None, Some(b'2')), "detached");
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
