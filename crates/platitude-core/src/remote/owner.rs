//! Whose a remote-tracking ref is, decided by git's rule: by the remotes'
//! fetch refspecs, never by the name's first segment ([`Owners`] says which
//! remotes it reads).
//!
//! git asks every remote which ref it fetches the tracking ref from
//! (`branch.c`'s `validate_remote_tracking_branch` / `setup_tracking`,
//! [`super::refspec::fetched_from`]); the one remote that answers owns it.
//! Measured on 2.55, for `refs/remotes/gone/main` where no remote's
//! refspecs fetch into it (`gone` removed from the config by hand, a
//! negative refspec, a remote with no refspec), or where two remotes'
//! refspecs do:
//!
//! - `git switch --create <b> --track gone/main` fails (`cannot set up
//!   tracking information; starting point 'gone/main' is not a branch`, or
//!   `not tracking: ambiguous information for ref`, 128) — after it has put
//!   the working tree and the index on the ref's commit, HEAD left where it
//!   was; under the ambiguous refusal `<b>` is made as well, and git's
//!   default (no `--track`) fails the same way. `--no-track` makes `<b>`
//!   with no upstream, in both.
//! - `git branch --set-upstream-to=refs/remotes/gone/main <b>` refuses in
//!   the same words, 128, writing nothing — so a press makes `<b>` at the
//!   commit first and asks this after (`branch::track`).
//! - `git switch main` does not guess it (`invalid reference`).
//! - `git push gone --delete main` fails (`'gone' does not appear to be a
//!   git repository`); `git branch -d -r gone/main` deletes it.

use super::list::Remote;
use super::refspec::fetched_from;

/// The remotes as the owners of the tracking refs: each listed remote's
/// name, in the listing's order (by name, `super::list`), and its
/// `remote.<name>.fetch` refspecs in the order git reads them. Read with
/// the remotes themselves (`super::Remotes`), so a listing and the owners
/// it is read against come from one config read.
///
/// The listed remotes are those with a URL (`super::list`). git counts a
/// remote any `remote.<name>.*` key makes, so a hand-written one with a
/// `fetch` and no URL owns refs for git and not here: alone it leaves them
/// unowned, beside another it hides git's ambiguity. Such a configuration
/// is exceptional and gets no mechanism of its own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Owners {
    remotes: Vec<(String, Vec<String>)>,
}

/// The one remote that owns a tracking ref, and the ref over there it is
/// fetched from (`refs/heads/main`; `refs/pull/1/head` under a refspec of
/// its own).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner<'a> {
    pub remote: &'a str,
    pub from: String,
}

impl Owner<'_> {
    /// The branch over there, where the ref is fetched from one.
    pub fn branch(&self) -> Option<&str> {
        self.from.strip_prefix("refs/heads/")
    }
}

/// Whose a tracking ref is, as far as what a row of it can do goes
/// ([`Owners::owning`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Owning {
    /// No remote fetches into it: git sets up no tracking on it.
    #[default]
    Nobody,
    /// Two or more remotes fetch into it — a hand-written config, which git
    /// calls a configuration error (`not tracking: ambiguous information
    /// for ref`, with a hint naming the remotes): git sets up tracking for
    /// none of them.
    Shared,
    /// One remote fetches into it, under a name that is not the remote's,
    /// from a ref that is no branch (`+refs/pull/*/head:refs/remotes/prs/*`;
    /// under the remote's own name, `origin/pr/12` reads as the branch
    /// `pr/12` — [`Owners::branch_of`]): git tracks it — `git switch --track
    /// prs/12` makes `12` follow `origin`'s `refs/pull/12/head` —, and no
    /// branch over there is known to delete or rename.
    Ref,
    /// One remote fetches into it, and a branch over there is known
    /// ([`Owners::branch_of`]).
    Branch,
}

impl Owning {
    pub fn word(self) -> &'static str {
        match self {
            Self::Nobody => "nobody",
            Self::Shared => "shared",
            Self::Ref => "ref",
            Self::Branch => "branch",
        }
    }

    /// The word back; any other is [`Self::Nobody`].
    pub fn from_word(word: &str) -> Self {
        match word {
            "shared" => Self::Shared,
            "ref" => Self::Ref,
            "branch" => Self::Branch,
            _ => Self::Nobody,
        }
    }
}

impl Owners {
    pub fn of_remotes(remotes: &[Remote]) -> Self {
        Self {
            remotes: remotes
                .iter()
                .map(|remote| (remote.name.clone(), remote.fetch.clone()))
                .collect(),
        }
    }

    /// The owner of the tracking ref listed as `short` (`origin/main`, the
    /// ref `refs/remotes/origin/main`): the one remote whose refspecs fetch
    /// into it. `None` where none does, and where more than one does — git
    /// sets up tracking for neither.
    pub fn of(&self, short: &str) -> Option<Owner<'_>> {
        let mut owners = self.fetching(short);
        let owner = owners.next()?;
        owners.next().is_none().then_some(owner)
    }

    /// Whether `remote`'s refspecs fetch into the tracking ref `short` —
    /// alone, or beside another remote's (`my`'s default writes
    /// `my/fork/main` as `my/fork`'s does): whether the reading is one of
    /// the remote's, owned or not.
    pub fn fetches_into(&self, remote: &str, short: &str) -> bool {
        self.fetching(short).any(|owner| owner.remote == remote)
    }

    /// The names of every remote whose refspecs fetch into the tracking ref
    /// `short`, in the listing's order (by name) — whose fetch settings the
    /// words for a reading two remotes fetch into name (`Words.sharedFetch`).
    pub fn fetchers(&self, short: &str) -> Vec<&str> {
        self.fetching(short).map(|owner| owner.remote).collect()
    }

    /// Every remote whose refspecs fetch into the tracking ref `short`, in
    /// the listing's order.
    fn fetching(&self, short: &str) -> impl Iterator<Item = Owner<'_>> {
        let dst = super::TrackingRef::listed(short);
        self.remotes.iter().filter_map(move |(name, refspecs)| {
            fetched_from(refspecs.iter().map(String::as_str), dst.as_str()).map(|from| Owner {
                remote: name.as_str(),
                from,
            })
        })
    }

    /// Remotes called `names`, each with the refspec `git remote add` writes.
    #[cfg(test)]
    pub(crate) fn defaults<'a>(names: impl IntoIterator<Item = &'a str>) -> Self {
        Self {
            remotes: names
                .into_iter()
                .map(|name| {
                    (
                        name.to_string(),
                        vec![format!("+refs/heads/*:refs/remotes/{name}/*")],
                    )
                })
                .collect(),
        }
    }

    /// The branch over there the tracking ref `short` mirrors, on its
    /// owner ([`Self::of`]): the row's name past the owner's
    /// (`origin/feature/x` is `feature/x`), else — fetched into a name
    /// that is not the owner's — the branch it is fetched from. `None`
    /// where it has no one owner, or neither names a branch.
    ///
    /// The name past the owner's, not the ref it is fetched from, wherever
    /// the two part: a refspec that renames
    /// (`refs/heads/main:refs/remotes/origin/trunk`, listed before the
    /// default) reads as `trunk` over there (`super::TrackedBranch`).
    pub fn branch_of(&self, short: &str) -> Option<super::RemoteBranch> {
        let owner = self.of(short)?;
        let branch = Self::branch_on(short, &owner)?;
        Some(super::RemoteBranch {
            remote: owner.remote.to_string(),
            branch: branch.to_string(),
        })
    }

    /// [`Self::branch_of`]'s branch, on the owner `owner` of `short`.
    fn branch_on<'s>(short: &'s str, owner: &'s Owner<'_>) -> Option<&'s str> {
        short
            .strip_prefix(owner.remote)
            .and_then(|rest| rest.strip_prefix('/'))
            .or_else(|| owner.branch())
    }

    /// Whose the tracking ref `short` is: no remote's, two or more remotes',
    /// one's with no branch over there known ([`Self::branch_of`] names
    /// none), or one's with one.
    pub fn owning(&self, short: &str) -> Owning {
        let mut owners = self.fetching(short);
        let Some(owner) = owners.next() else {
            return Owning::Nobody;
        };
        if owners.next().is_some() {
            Owning::Shared
        } else if Self::branch_on(short, &owner).is_some() {
            Owning::Branch
        } else {
            Owning::Ref
        }
    }

    /// The local branch a press on the tracking ref `short` makes and lands
    /// on: the name past the name of a remote that fetches into it
    /// ([`Self::branch_of`]'s rule; of two, the longer name — `my/fork/main`
    /// is `main` beside `my` and `my/fork`), else the name past its first
    /// segment, as `git switch --track` names one fetched into a name that
    /// is not its owner's (`checkout.c`: `prs/12` makes `12`, `mirror/other`
    /// makes `other`) — and a reading no remote fetches into is named the
    /// same (`gone/main` makes `main`; user decision — ask before changing):
    /// git names none for it, and the press makes the branch at the commit
    /// the row showed whoever owns it (`branch::CheckoutTarget::Create`) or,
    /// where `main` is there, asks to move it — never a branch called after
    /// the whole reading, which would read as the remote one. `None` where
    /// nothing is left past the first segment.
    pub fn local_of(&self, short: &str) -> Option<String> {
        self.fetching(short)
            .filter_map(|owner| {
                short
                    .strip_prefix(owner.remote)
                    .and_then(|rest| rest.strip_prefix('/'))
            })
            .min_by_key(|rest| rest.len())
            .or_else(|| short.split_once('/').map(|(_, rest)| rest))
            .filter(|name| !name.is_empty())
            .map(str::to_string)
    }
}

impl crate::mem::Footprint for Owners {
    fn heap_bytes(&self) -> usize {
        self.remotes.heap_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owners(remotes: &[(&str, &[&str])]) -> Owners {
        Owners {
            remotes: remotes
                .iter()
                .map(|(name, refspecs)| {
                    (
                        (*name).to_string(),
                        refspecs.iter().map(|spec| (*spec).to_string()).collect(),
                    )
                })
                .collect(),
        }
    }

    fn default_for(name: &str) -> String {
        format!("+refs/heads/*:refs/remotes/{name}/*")
    }

    /// A remote's own name may hold a slash: the refspecs, not the name,
    /// say whose `my/fork/main` is. Beside a remote `my` (which `git remote
    /// add` refuses on 2.55 — `remote name 'my/fork' is a subset of
    /// existing remote 'my'` — and a hand-written config allows), both
    /// fetch into it, and git sets up tracking for neither.
    #[test]
    fn the_remote_whose_refspecs_fetch_into_the_ref_owns_it() {
        let (my, fork) = (default_for("my"), default_for("my/fork"));
        let alone = owners(&[("my/fork", &[fork.as_str()])]);
        let owner = alone.of("my/fork/main").expect("one owner");
        assert_eq!(
            (owner.remote, owner.from.as_str()),
            ("my/fork", "refs/heads/main")
        );
        let both = owners(&[("my", &[my.as_str()]), ("my/fork", &[fork.as_str()])]);
        assert_eq!(both.of("my/fork/main"), None);
        assert_eq!(
            both.branch_of("my/other")
                .map(|far| far.to_string())
                .as_deref(),
            Some("my/other")
        );
    }

    /// A reading left under a name no remote fetches into is no remote's,
    /// whatever its first segment says.
    #[test]
    fn a_ref_no_remote_fetches_into_has_no_owner() {
        let origin = default_for("origin");
        let all = owners(&[("origin", &[origin.as_str()])]);
        assert_eq!(all.of("gone/main"), None);
        assert_eq!(all.branch_of("gone/main"), None);
        assert_eq!(
            owners(&[("origin", &[])]).of("origin/main"),
            None,
            "a remote with no refspec"
        );
    }

    /// Two remotes fetching into one ref leave it no owner, for a reason
    /// of its own: git refuses to track it as ambiguous, not as fetched by
    /// no one.
    #[test]
    fn a_ref_two_remotes_fetch_into_has_no_owner() {
        let into_mirror = "+refs/heads/*:refs/remotes/mirror/*";
        let all = owners(&[("origin", &[into_mirror]), ("second", &[into_mirror])]);
        assert_eq!(all.of("mirror/main"), None);
        assert_eq!(all.owning("mirror/main"), Owning::Shared);
        assert_eq!(
            all.fetchers("mirror/main"),
            ["origin", "second"],
            "the remotes the words name, in the listing's order"
        );
        assert!(all.fetchers("gone/main").is_empty());
        assert_eq!(
            all.local_of("mirror/main").as_deref(),
            Some("main"),
            "a press lands on the name past the first segment all the same"
        );
        let one = owners(&[("origin", &[into_mirror])]);
        assert_eq!(
            one.of("mirror/main").map(|owner| owner.remote),
            Some("origin")
        );
        assert_eq!(one.owning("mirror/main"), Owning::Branch);
    }

    /// Over there the row's name past its owner's, wherever the ref is
    /// fetched from; the fetched-from branch where the row is not under
    /// the owner's name.
    #[test]
    fn the_branch_over_there_is_the_rows_name_past_its_owners() {
        let renames = "refs/heads/main:refs/remotes/origin/trunk";
        let default = default_for("origin");
        let all = owners(&[("origin", &[renames, default.as_str()])]);
        assert_eq!(
            all.of("origin/trunk").map(|owner| owner.from),
            Some("refs/heads/main".into())
        );
        assert_eq!(
            all.branch_of("origin/trunk")
                .map(|far| far.branch)
                .as_deref(),
            Some("trunk")
        );
        let mirror = owners(&[("origin", &["+refs/heads/*:refs/remotes/mirror/*"])]);
        assert_eq!(
            mirror
                .branch_of("mirror/other")
                .map(|far| far.to_string())
                .as_deref(),
            Some("origin/other")
        );
        let pulls = owners(&[("origin", &["+refs/pull/*/head:refs/remotes/prs/*"])]);
        let owner = pulls.of("prs/12").expect("origin's");
        assert_eq!(owner.branch(), None);
        assert_eq!(
            pulls.branch_of("prs/12"),
            None,
            "fetched from no branch, under another name"
        );
    }

    /// A ref one remote fetches from no branch is still that remote's: git
    /// tracks it. Only a ref no one remote fetches into is no one's.
    #[test]
    fn a_ref_fetched_from_no_branch_is_owned_with_no_branch_over_there() {
        let default = default_for("origin");
        let all = owners(&[(
            "origin",
            &[default.as_str(), "+refs/pull/*/head:refs/remotes/prs/*"],
        )]);
        assert_eq!(all.owning("origin/main"), Owning::Branch);
        assert_eq!(all.owning("prs/12"), Owning::Ref);
        assert_eq!(all.owning("gone/main"), Owning::Nobody);
        for owning in [Owning::Nobody, Owning::Shared, Owning::Ref, Owning::Branch] {
            assert_eq!(Owning::from_word(owning.word()), owning);
        }
    }

    /// The branch a press makes goes by the name past its owner's, and — the
    /// ref under another name — by the name past the first segment, as git
    /// names it; no one remote's, or two remotes', by the same rule.
    #[test]
    fn a_pressed_reading_lands_on_the_name_past_its_owners_or_past_the_first_segment() {
        let (my, fork) = (default_for("my"), default_for("my/fork"));
        let all = owners(&[
            ("my/fork", &[fork.as_str()]),
            (
                "origin",
                &[
                    "+refs/heads/*:refs/remotes/mirror/*",
                    "+refs/pull/*/head:refs/remotes/prs/*",
                ],
            ),
        ]);
        assert_eq!(all.local_of("my/fork/main").as_deref(), Some("main"));
        assert_eq!(all.local_of("mirror/other").as_deref(), Some("other"));
        assert_eq!(all.local_of("prs/12").as_deref(), Some("12"));
        assert_eq!(
            all.local_of("gone/main").as_deref(),
            Some("main"),
            "no owner: past the first segment"
        );
        assert_eq!(all.local_of("gone"), None, "nothing past it");
        let both = owners(&[("my", &[my.as_str()]), ("my/fork", &[fork.as_str()])]);
        assert_eq!(
            both.local_of("my/fork/main").as_deref(),
            Some("main"),
            "two owners: past the longer name"
        );
        assert!(both.fetches_into("my", "my/fork/main"), "one of `my`'s too");
        assert!(both.fetches_into("my/fork", "my/fork/main"));
        assert!(!all.fetches_into("my", "my/fork/main"), "`my/fork`'s alone");
    }
}
