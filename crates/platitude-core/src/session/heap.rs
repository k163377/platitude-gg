//! The session's own memory report -- what it is holding on to.

use super::*;

impl RepoSession {
    /// Part by part, only what outlives the operation that filled it (the
    /// memory budget is about the idle window). `refs-snapshot` is an
    /// `Arc` the sidebar models hold too — counted in full on both sides,
    /// and the app's report says so.
    pub fn heap_report(&self) -> Vec<crate::mem::Part> {
        use crate::mem::{Footprint as _, Part};
        let shared = self.lock_shared();
        let mut parts = vec![
            Part::of("sent-rows", &shared.sent_rows),
            Part::new(
                "walked-rows",
                shared.walked.heap_bytes(),
                shared.walked.len(),
            ),
            Part::new(
                "label-map",
                shared.label_map.heap_bytes(),
                shared.label_map.len(),
            ),
            Part::new("applied", shared.applied.heap_bytes(), shared.applied.len()),
            Part::new(
                "graph-builder",
                shared.builder.heap_bytes(),
                shared.builder.tracked_oids(),
            ),
            Part::new(
                "publish-marks",
                shared.publish_marks.heap_bytes(),
                shared.publish_marks.tracked_oids(),
            ),
            Part::new("undrawn", shared.undrawn.heap_bytes(), shared.undrawn.len()),
        ];
        drop(shared);

        let snapshot = relock(&self.last_snapshot).clone();
        let (snap_bytes, snap_refs) = match &snapshot {
            Some(s) => (
                s.heap_bytes(),
                s.locals.len() + s.remotes.len() + s.tags.len(),
            ),
            None => (0, 0),
        };
        parts.push(Part::new("refs-snapshot", snap_bytes, snap_refs));

        let index = self.remote_tag_index();
        parts.push(Part::new(
            "remote-tag-index",
            index.heap_bytes(),
            index.len(),
        ));

        let marks = Arc::clone(&relock(&self.eol_marks));
        parts.push(Part::new("eol-marks", marks.heap_bytes(), marks.len()));

        // The rows are an `Arc` the consumer was sent, counted in full here
        // as the refs snapshot is.
        let (status_bytes, status_rows) = relock(&self.status_told).weight();
        parts.push(Part::new("status-told", status_bytes, status_rows));

        let (base_bytes, base_count) = {
            let g = relock(&self.eol_baselines);
            (g.heap_bytes(), g.len())
        };
        parts.push(Part::new("eol-baselines", base_bytes, base_count));
        parts
    }
}
