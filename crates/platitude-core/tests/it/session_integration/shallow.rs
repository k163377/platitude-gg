//! Where a shallow clone's history stops, read as a walk lands
//! (`RepoSession::read_shallow`): what the menus grey a rewrite reaching
//! under it by (`menu::Shallow`).

use crate::support::remote::shallow_clone;
use crate::support::session::{CaptureSink, open_by};
use crate::support::{TestRepo, oid};
use platitude_core::oid::Oid;
use platitude_core::session::{RuleBook, SessionEvent};

/// The edges the first walk told, once it has.
async fn told(sink: &CaptureSink) -> Vec<Oid> {
    sink.wait_for("the edges told", |evs| {
        evs.iter().rev().find_map(|e| match e {
            SessionEvent::ShallowRead { edges } => Some(edges.as_ref().clone()),
            _ => None,
        })
    })
    .await
}

/// A clone cut at `--depth 2` stops under its older commit, and says so as
/// its first walk lands; a whole history stops nowhere, and says that too.
#[tokio::test(flavor = "multi_thread")]
async fn the_first_walk_tells_where_a_shallow_clones_history_stops() {
    let (_source, clone, held) = shallow_clone(4, 2);
    let (sink, session) = open_by(&clone, &RuleBook::default());
    assert_eq!(told(&sink).await, [oid(&held[0])]);
    session.close_and_wait().await;

    let mut whole = TestRepo::init();
    whole.commit_file("a.txt", "one\n", "root");
    let (sink, session) = open_by(&whole.path, &RuleBook::default());
    assert!(told(&sink).await.is_empty(), "a whole history");
    session.close_and_wait().await;
}
