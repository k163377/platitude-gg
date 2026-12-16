//! The graph on screen as the UI model has it, laid-again graphs included:
//! each commit with the names of its chips.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use platitude_core::session::{RepoSession, SessionEvent};

use super::graph::replay_screen;
use super::session::CaptureSink;

pub type Screen = BTreeMap<String, BTreeSet<String>>;

/// Each drawn commit, by id, with the names of its chips.
fn chips(events: &[SessionEvent]) -> Screen {
    replay_screen(events)
        .into_values()
        .filter(|row| !row.oid_hex.is_empty())
        .map(|row| {
            let names = row.labels.iter().map(|label| label.text.to_string());
            (row.oid_hex, names.collect())
        })
        .collect()
}

/// The screen a test wants: each commit, with the names of its chips.
pub fn screen(rows: &[(&str, &[&str])]) -> Screen {
    rows.iter()
        .map(|(oid, names)| {
            let names = names.iter().map(|name| (*name).to_string());
            ((*oid).to_string(), names.collect())
        })
        .collect()
}

pub async fn screen_is(sink: &CaptureSink, what: &str, want: &Screen) {
    sink.wait_for(what, |evs| (chips(evs) == *want).then_some(()))
        .await;
}

/// The screen now, every pass asked for having ended.
pub fn screen_now(sink: &CaptureSink) -> Screen {
    chips(&sink.events.lock().expect("the events"))
}

/// Every graph pass and laying asked so far has ended: what was put on or
/// off the graph has drawn, the walk it asked for included.
pub async fn passes_ended(session: &Arc<RepoSession>) {
    super::wait::bounded("the graph's passes", session.wait_for_graph_passes()).await;
}
