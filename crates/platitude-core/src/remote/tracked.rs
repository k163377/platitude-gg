//! A remote branch as this repository lists it.

use super::{RemoteBranch, TrackingRef};

/// A remote branch as a row here shows it — `origin/feature/x`, the
/// remote-tracking ref `refs/remotes/origin/feature/x` — with the branch
/// over there it mirrors. What a press on such a row carries.
///
/// The row's name stays whole for everything about the ref here: the row's
/// key, the ref a write copies from, what leaves the graph. The far side
/// is read off it once, as this is built, for what goes to the remote —
/// nothing downstream cuts the name again, and nothing joins the halves
/// back into it ([`RemoteBranch`] is for names given apart).
///
/// The reading is the branch on the remote whose fetch refspecs own the
/// row ([`super::Owners::branch_of`]), named as the default fetch refspec
/// mirrors it (`+refs/heads/*:refs/remotes/<remote>/*`). A refspec that
/// renames (`refs/heads/main:refs/remotes/origin/trunk`) is not followed:
/// the far side comes out as the row's own half (`trunk`). Where the
/// remote has no such branch the delete sent there fails — in a replace,
/// after the new name is made; where it has one, the row's commit is all
/// that leases it. Such a configuration is exceptional and gets no
/// mechanism of its own (user decision — ask before changing).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackedBranch {
    short: String,
    far: RemoteBranch,
}

impl TrackedBranch {
    /// The row listed as `short`, read against the remotes this repository
    /// has. `None` for a row no one remote owns, or owns with no branch
    /// over there: it names no remote branch to address, and git refuses
    /// what would go there (`super::Owners`).
    pub fn listed(short: &str, owners: &super::Owners) -> Option<Self> {
        Some(Self {
            short: short.to_string(),
            far: owners.branch_of(short)?,
        })
    }

    /// The name the row is listed and keyed under (`origin/feature/x`).
    pub fn short(&self) -> &str {
        &self.short
    }

    /// The remote-tracking ref itself, `refs/remotes/<short>`.
    pub fn tracking_ref(&self) -> TrackingRef {
        TrackingRef::listed(&self.short)
    }

    /// The branch over there this row mirrors.
    pub fn far(&self) -> &RemoteBranch {
        &self.far
    }

    /// A branch called `name` on the same remote: where a replace, or a
    /// rename carried over, sends the new name.
    pub fn beside(&self, name: &str) -> RemoteBranch {
        RemoteBranch {
            remote: self.far.remote.clone(),
            branch: name.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(short: &str, remotes: &[&str]) -> Option<TrackedBranch> {
        TrackedBranch::listed(
            short,
            &super::super::Owners::defaults(remotes.iter().copied()),
        )
    }

    /// The row's name comes back as it went in, whatever the far side
    /// reads as: a remote's own name may hold a slash.
    #[test]
    fn the_row_keeps_its_name_and_the_far_side_is_on_the_owning_remote() {
        let row = listed("team/fork/feature/x", &["origin", "team/fork"]).expect("a remote row");
        assert_eq!(row.short(), "team/fork/feature/x");
        assert_eq!(
            row.tracking_ref().as_str(),
            "refs/remotes/team/fork/feature/x"
        );
        assert_eq!(
            row.far(),
            &RemoteBranch {
                remote: "team/fork".to_string(),
                branch: "feature/x".to_string(),
            }
        );
        assert_eq!(row.beside("renamed").to_string(), "team/fork/renamed");
    }

    /// No configured remote owns the name — refs a removed remote left, a
    /// refspec turned away, or no remotes read: it names no remote to
    /// address. Its first segment is no remote to git either (`'gone' does
    /// not appear to be a git repository`).
    #[test]
    fn a_row_no_configured_remote_owns_is_no_remote_branch() {
        assert_eq!(listed("gone/feature/x", &["origin"]), None);
        assert_eq!(listed("origin/main", &[]), None);
    }

    #[test]
    fn a_name_no_slash_divides_is_no_remote_row() {
        assert_eq!(listed("main", &["origin"]), None);
    }
}
