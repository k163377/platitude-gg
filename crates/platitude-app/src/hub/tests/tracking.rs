//! What a branch made off a reading git set to track nothing reaches the
//! tab as (`SessionEvent::NotTracking` → `TabMsg::NotTracking`): the
//! menu's word for whose the reading is, and the remotes the words name.
use super::super::*;
use crate::encode::NotTracked;
use platitude_core::remote::{Owning, TrackingRef};
use sink::BridgeSink;

#[test]
fn a_branch_git_tracks_nothing_for_reaches_the_tab_in_the_reasons_words() {
    let feeds = Arc::new(Feeds::default());
    let sink = BridgeSink::new(Arc::clone(&feeds), 1, Arc::default());
    for (owning, fetchers) in [
        (Owning::Nobody, Vec::new()),
        (Owning::Shared, vec!["mirror", "origin"]),
    ] {
        sink.event(SessionEvent::NotTracking {
            local: "x".into(),
            reading: TrackingRef::listed("origin/x"),
            owning,
            fetchers: fetchers.into_iter().map(str::to_string).collect(),
        });
    }
    let told: Vec<NotTracked> = feeds
        .tab
        .drain()
        .into_iter()
        .filter_map(|message| match message {
            TabMsg::NotTracking(told) => Some(told),
            _ => None,
        })
        .collect();
    let said = |why: &str, fetchers: &[&str]| NotTracked {
        local: "x".into(),
        reading: "origin/x".into(),
        why: why.into(),
        fetchers: fetchers.iter().map(|name| (*name).to_string()).collect(),
    };
    assert_eq!(
        told,
        [said("unowned", &[]), said("shared", &["mirror", "origin"])]
    );
}
