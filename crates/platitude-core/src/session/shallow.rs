//! Where a shallow clone's history stops: the commits whose parents were
//! never fetched, which a rewrite reaching under one cannot name an
//! upstream for (`sequencer::plan::Base::Unfetched`) — what the menus grey
//! those rewrites by.

use super::*;

impl RepoSession {
    /// The commits the clone's history stops under, read as a walk lands —
    /// one file read, no git — and told where they moved
    /// ([`SessionEvent::ShallowRead`]); the first read is told whatever it
    /// says. A `fetch --deepen` or `--unshallow` moves them with the rows
    /// the walk after it draws. One that could not be read tells nothing.
    /// Takes the walk's lock: never called under it.
    pub(super) fn read_shallow(&self) {
        let Some(path) = self
            .lock_info()
            .as_ref()
            .map(|info| info.shallow_path.clone())
        else {
            return;
        };
        let Some(edges) = crate::repo::shallow_edges(&path) else {
            return;
        };
        let Some(mut shared) = self.store_shared() else {
            return;
        };
        if shared
            .shallow
            .as_ref()
            .is_some_and(|told| told.as_slice() == edges.as_slice())
        {
            return;
        }
        let edges = Arc::new(edges);
        shared.shallow = Some(Arc::clone(&edges));
        // Under the lock, so two walks landing together tell in the order
        // they recorded.
        self.sink.event(SessionEvent::ShallowRead { edges });
    }
}
