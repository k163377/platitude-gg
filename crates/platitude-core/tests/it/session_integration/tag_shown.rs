//! One tag on a graph that draws none (`session::shown_tag`): its chip
//! comes back, the walk starts from it so the commits only it reaches get
//! rows, no other tag comes with it, it stays while the history is on what
//! it brought, it follows a rename and goes with a delete, and the eye's
//! toggle takes it off. Where the rows stand as they are, the screen
//! follows with no walk.

use std::collections::{BTreeMap, BTreeSet};

use crate::support::TestRepo;
use crate::support::graph::{SeenRow, replay_screen};
use crate::support::oid;
use crate::support::session::{CaptureSink, TestSession, open_unawaited, pass_of, write_settled};
use platitude_core::session::{NameWrite, Recording, RelaidRow, SessionEvent};

type Screen = BTreeMap<String, BTreeSet<String>>;

/// Each drawn commit, by id, with the names of its chips.
fn chips(rows: &BTreeMap<u32, SeenRow>) -> Screen {
    rows.values()
        .filter(|row| !row.oid_hex.is_empty())
        .map(|row| {
            let names = row.labels.iter().map(|label| label.text.to_string());
            (row.oid_hex.clone(), names.collect())
        })
        .collect()
}

/// The screen: each commit, with the names of its chips.
fn screen(rows: &[(&str, &[&str])]) -> Screen {
    rows.iter()
        .map(|(oid, names)| {
            let names = names.iter().map(|name| (*name).to_string());
            ((*oid).to_string(), names.collect())
        })
        .collect()
}

/// The screen as the UI model has it, laid-again graphs included.
async fn screen_is(sink: &CaptureSink, what: &str, want: &Screen) {
    sink.wait_for(what, |evs| {
        (chips(&replay_screen(evs)) == *want).then_some(())
    })
    .await;
}

/// The screen now, every pass asked for having ended.
fn screen_now(sink: &CaptureSink) -> Screen {
    chips(&replay_screen(&sink.events.lock().expect("the events")))
}

/// Every graph pass and laying asked so far has ended: what a tag put on
/// or off has drawn, the walk it asked for included.
async fn passes_ended(session: &std::sync::Arc<platitude_core::session::RepoSession>) {
    crate::support::wait::bounded("the graph's passes", session.wait_for_graph_passes()).await;
}

/// The walks the session has sent so far, landed or swapped in.
fn walks(sink: &CaptureSink) -> usize {
    let events = sink.events.lock().expect("the events");
    events.iter().filter_map(pass_of).count()
}

/// The graphs laid again off the walk's record so far, and whether the
/// last of them drew `oid_hex`.
fn relays(sink: &CaptureSink, oid_hex: &str) -> (usize, bool) {
    let events = sink.events.lock().expect("the events");
    let laid: Vec<&Vec<RelaidRow>> = events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::LogRelaid { rows, .. } => Some(rows),
            _ => None,
        })
        .collect();
    let drew = laid.last().is_some_and(|rows| {
        rows.iter().any(|row| match row {
            RelaidRow::Moved { oid, .. } => oid.to_hex() == oid_hex,
            RelaidRow::Made(_) => false,
        })
    });
    (laid.len(), drew)
}

/// `base` on main wearing the tags `onmain` and `other`, and two commits
/// only the tag `islet` reaches: `under`, and `islet` on it.
struct Islet {
    repo: TestRepo,
    base: String,
    under: String,
    islet: String,
}

fn islet_repo() -> Islet {
    let mut repo = TestRepo::init();
    let base = repo.commit_file_id("f.txt", "0\n", "base");
    repo.git(&["checkout", "--detach", "HEAD"]);
    let under = repo.commit_file_id("g.txt", "t\n", "tag only work");
    let islet = repo.commit_file_id("g.txt", "u\n", "more tag only work");
    repo.git(&["tag", "islet"]);
    repo.git(&["checkout", "main"]);
    // Two tags on a commit a branch reaches, so the cut has to keep one
    // tag among others.
    repo.git(&["tag", "onmain"]);
    repo.git(&["tag", "other"]);
    Islet {
        repo,
        base,
        under,
        islet,
    }
}

impl Islet {
    fn bare(&self) -> Screen {
        screen(&[(&self.base, &["main"])])
    }

    fn with_onmain(&self) -> Screen {
        screen(&[(&self.base, &["main", "onmain"])])
    }

    /// The tag `name` on `islet`, with the commits only it reaches.
    fn with_islet(&self, name: &str) -> Screen {
        screen(&[
            (&self.base, &["main"]),
            (&self.islet, &[name]),
            (&self.under, &[]),
        ])
    }

    /// The session on it with the eye shut, the tag-less graph drawn and
    /// every pass ended.
    async fn shut(&self) -> (std::sync::Arc<CaptureSink>, TestSession) {
        let (sink, session) = open_unawaited(&self.repo);
        let opened = sink.opened_graph(&session, 3).await;
        session.set_include_tags(false);
        sink.pass_after("the tag-less graph", opened.generation)
            .await;
        screen_is(&sink, "no tag drawn", &self.bare()).await;
        sink.opened_graph(&session, 1).await;
        (sink, session)
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tag_shown_on_a_graph_of_none_draws_itself_alone() {
    let r = islet_repo();
    let (base, under, islet) = (&r.base, &r.under, &r.islet);
    let (sink, session) = r.shut().await;
    let bare = r.bare();

    // A tag on a commit with a row: its chip, and no walk.
    let walked = walks(&sink);
    session.show_tag(Some("onmain"));
    let with_onmain = r.with_onmain();
    screen_is(&sink, "the tag on a row there", &with_onmain).await;
    passes_ended(&session).await;
    assert_eq!(walks(&sink), walked, "a chip is no walk");

    // A tag on a commit with none: the walk brings it and what only it
    // reaches, and the tag before goes.
    session.show_tag(Some("islet"));
    let with_islet = r.with_islet("islet");
    screen_is(
        &sink,
        "the tag and the commits only it reaches",
        &with_islet,
    )
    .await;
    sink.opened_graph(&session, 3).await;

    // The history on a commit only the tag brought keeps it: taken off,
    // the row would go from under the click.
    session.reading_at(Some(oid(under)));
    passes_ended(&session).await;
    assert_eq!(screen_now(&sink), with_islet);

    // Anywhere else takes it off, the rows it alone held with it — laid
    // again off the walk's record, not walked for.
    let (laid, _) = relays(&sink, islet);
    session.reading_at(Some(oid(base)));
    screen_is(&sink, "no tag once the history left it", &bare).await;
    let (relaid, drew) = relays(&sink, islet);
    assert!(relaid > laid && !drew, "the rows went with a laying");
    passes_ended(&session).await;

    // A tag on the commit the history is on stays; taken off, it is a
    // chip again, and no walk.
    session.show_tag(Some("onmain"));
    session.reading_at(Some(oid(base)));
    screen_is(&sink, "the tag where the history is", &with_onmain).await;
    passes_ended(&session).await;
    let walked = walks(&sink);
    session.show_tag(None);
    screen_is(&sink, "no tag again", &bare).await;
    passes_ended(&session).await;
    assert_eq!(walks(&sink), walked, "a chip off is no walk");

    // Opened, the eye draws every tag, and the restart's first pass — which
    // walks no tag — keeps the commits the shown tag brought, for a history
    // read on one. Shut again, the graph draws no tag.
    session.show_tag(Some("islet"));
    screen_is(&sink, "the tag shown once more", &with_islet).await;
    let shown = sink.opened_graph(&session, 3).await;
    session.set_include_tags(true);
    let first = sink.pass_after("every tag", shown.generation).await;
    assert_eq!(
        first.total, 3,
        "the tag-less first pass keeps what the tag brought"
    );
    let every = screen(&[
        (base, &["main", "onmain", "other"]),
        (islet, &["islet"]),
        (under, &[]),
    ]);
    screen_is(&sink, "every tag drawn", &every).await;
    let open = sink.opened_graph(&session, 3).await;
    session.set_include_tags(false);
    sink.pass_after("shut again", open.generation).await;
    screen_is(&sink, "no tag after the toggle", &bare).await;

    session.close_and_wait().await;
}

/// A walk reads which tag it starts from as it sets off: one the tag was
/// taken off from while it was out lands with that tag's rows, which the
/// screen then lays off again (`RepoSession::draw_shown_if_moved`).
// `worker_threads = 2`: the hook below parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_walk_out_for_a_tag_taken_off_since_is_drawn_over() {
    let r = islet_repo();
    let (sink, session) = r.shut().await;
    session.set_recording(Recording::WithBackground);
    let walk_started = |e: &SessionEvent| matches!(e, SessionEvent::CommandStarted { display, .. } if display.contains(" log "));
    // The walk `islet` asks for, held once it has read its starts.
    let release = sink.park_once("the shown tag's walk", walk_started);
    session.show_tag(Some("islet"));
    sink.wait_for("the tag's walk parked", |evs| {
        evs.iter().any(walk_started).then_some(())
    })
    .await;
    // Another tag put up meanwhile, on a row there: a chip, drawn at once.
    session.show_tag(Some("onmain"));
    screen_is(
        &sink,
        "the other tag while the walk is out",
        &r.with_onmain(),
    )
    .await;
    release.send(()).expect("let the walk go");
    passes_ended(&session).await;
    assert_eq!(
        screen_now(&sink),
        r.with_onmain(),
        "the rows the walk brought for the tag taken off went"
    );

    session.close_and_wait().await;
}

/// The tag shown goes on under its new name when it is renamed here, and
/// goes when it is deleted: one made again by that name is not the one a
/// click put up.
#[tokio::test(flavor = "multi_thread")]
async fn the_shown_tag_follows_its_rename_and_goes_with_its_delete() {
    let r = islet_repo();
    let (sink, session) = r.shut().await;
    session.show_tag(Some("islet"));
    screen_is(&sink, "the tag shown", &r.with_islet("islet")).await;
    passes_ended(&session).await;

    let id = session
        .submit(NameWrite::RenameTag {
            from: "islet".into(),
            to: "isle".into(),
        })
        .map(|asked| asked.id)
        .expect("accepted");
    write_settled(&sink, id).await;
    screen_is(&sink, "the tag under its new name", &r.with_islet("isle")).await;

    let id = session
        .submit(NameWrite::DeleteTag {
            name: "isle".into(),
            at: crate::support::seen::at(&session, "refs/tags/isle"),
        })
        .map(|asked| asked.id)
        .expect("accepted");
    write_settled(&sink, id).await;
    let id = session
        .submit(NameWrite::CreateTag {
            name: "isle".into(),
            at: Some(oid(&r.base)),
        })
        .map(|asked| asked.id)
        .expect("accepted");
    write_settled(&sink, id).await;
    passes_ended(&session).await;
    assert_eq!(screen_now(&sink), r.bare(), "a tag made again is not shown");

    session.close_and_wait().await;
}
