//! A session whose git cannot run, over a repository that is not there: the
//! ground for what a session answers ahead of any read ([`crate::refusing`]).

use super::super::*;

/// A consumer that reads nothing it is told.
struct Unheard;

impl SessionSink for Unheard {
    fn event(&self, _: SessionEvent) {}
}

/// A session under `rules` that no consumer hears: every git of it fails at
/// its spawn.
pub(in crate::session) fn session(rules: RuleBook) -> Arc<RepoSession> {
    RepoSession::open(
        crate::refusing::git().0,
        tokio::runtime::Handle::current(),
        OpenAt {
            path: crate::refusing::nowhere(),
            home: None,
        },
        Arc::new(Unheard),
        None,
        rules,
    )
}
