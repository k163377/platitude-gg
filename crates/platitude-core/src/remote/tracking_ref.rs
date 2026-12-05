//! A remote-tracking ref by its full name — the one place a remote branch's
//! listed name (`origin/main`) is turned into the ref it is read from
//! (`refs/remotes/origin/main`).

use std::fmt;

/// The remote-tracking ref `refs/remotes/<short>`, as the listing names its
/// row (`origin/feature/x`). What a write's footprint and a press's
/// reliance name a remote branch by (`footprint::Scope::Tracking`), and the
/// ref a git argument reads it from.
///
/// The name is the default fetch refspec's (`+refs/heads/*:refs/remotes/<remote>/*`):
/// the listing names the row by the ref itself, so a row and the ref agree
/// whatever refspec put it there; a remote branch named from its pair
/// ([`super::RemoteBranch::tracking_ref`]) agrees only under the default
/// one. The field is private, so every name is built here.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TrackingRef(String);

/// Where every remote-tracking ref lives.
const PREFIX: &str = "refs/remotes/";

impl TrackingRef {
    /// The ref the listing names `short` (`origin/main`).
    pub fn listed(short: &str) -> Self {
        Self(format!("{PREFIX}{short}"))
    }

    /// A full name read back (`refs/remotes/...`, as [`Self::as_str`] spells
    /// it); `None` for a name outside `refs/remotes/` or with nothing after
    /// it.
    pub(crate) fn from_full(full: &str) -> Option<Self> {
        full.strip_prefix(PREFIX)
            .filter(|short| !short.is_empty())
            .map(|_| Self(full.to_string()))
    }

    /// The full name, `refs/remotes/<short>`.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name the listing gives it (`origin/main`).
    pub fn short(&self) -> &str {
        &self.0[PREFIX.len()..]
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

/// The full name.
impl fmt::Display for TrackingRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_listed_name_comes_back_as_the_short_one() {
        let ours = TrackingRef::listed("team/fork/feature/x");
        assert_eq!(ours.as_str(), "refs/remotes/team/fork/feature/x");
        assert_eq!(ours.short(), "team/fork/feature/x");
        assert_eq!(TrackingRef::from_full(ours.as_str()), Some(ours));
    }

    #[test]
    fn a_name_outside_the_remote_tracking_refs_reads_back_as_none() {
        assert_eq!(TrackingRef::from_full("refs/heads/main"), None);
        assert_eq!(TrackingRef::from_full("refs/remotes/"), None);
        assert_eq!(TrackingRef::from_full("origin/main"), None);
    }
}
