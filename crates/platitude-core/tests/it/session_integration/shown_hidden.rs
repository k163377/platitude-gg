//! One hidden thing put on the graph past the rules
//! (`session::shown_hidden`): its chip comes back, the walk starts from it
//! so the commits only it reaches get rows, nothing else comes with it, it
//! stays while the history is on what it brought, a tag follows a rename
//! and goes with a delete, and a press on an eye over it takes it off. Where
//! the rows stand as they are, the screen follows with no walk.

use std::sync::Arc;

use crate::support::TestRepo;
use crate::support::oid;
use crate::support::screen::{Screen, passes_ended, screen, screen_is, screen_now};
use crate::support::session::{
    CaptureSink, TestSession, open_by, open_hiding, open_unawaited, pass_of, poll_landed,
    write_settled,
};
use platitude_core::hiding::TAGS;
use platitude_core::session::{NameWrite, Recording, RelaidRow, SessionEvent};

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

    /// The session on it with the tags hidden whole, the graph drawn without
    /// them and every pass ended.
    async fn shut(&self) -> (Arc<CaptureSink>, TestSession) {
        let (sink, session) = open_unawaited(&self.repo);
        sink.opened_graph(&session, 3).await;
        session.toggle_hiding(TAGS, []);
        screen_is(&sink, "no tag drawn", &self.bare()).await;
        sink.opened_graph(&session, 1).await;
        (sink, session)
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hidden_tag_shown_draws_itself_alone() {
    let r = islet_repo();
    let (base, under, islet) = (&r.base, &r.under, &r.islet);
    let (sink, session) = r.shut().await;
    let bare = r.bare();

    // A tag on a commit with a row: its chip, and no walk.
    let walked = walks(&sink);
    session.show_hidden(Some("refs/tags/onmain"));
    let with_onmain = r.with_onmain();
    screen_is(&sink, "the tag on a row there", &with_onmain).await;
    passes_ended(&session).await;
    assert_eq!(walks(&sink), walked, "a chip is no walk");

    // A tag on a commit with none: the walk brings it and what only it
    // reaches, and the tag before goes.
    session.show_hidden(Some("refs/tags/islet"));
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
    session.show_hidden(Some("refs/tags/onmain"));
    session.reading_at(Some(oid(base)));
    screen_is(&sink, "the tag where the history is", &with_onmain).await;
    passes_ended(&session).await;
    let walked = walks(&sink);
    session.show_hidden(None);
    screen_is(&sink, "no tag again", &bare).await;
    passes_ended(&session).await;
    assert_eq!(walks(&sink), walked, "a chip off is no walk");

    // The rules showing the tags again draw every one; hidden again, the one
    // the click had put there is not back.
    session.show_hidden(Some("refs/tags/islet"));
    screen_is(&sink, "the tag shown once more", &with_islet).await;
    session.toggle_hiding(TAGS, []);
    let every = screen(&[
        (base, &["main", "onmain", "other"]),
        (islet, &["islet"]),
        (under, &[]),
    ]);
    screen_is(&sink, "every tag drawn", &every).await;
    passes_ended(&session).await;
    session.show_hidden(Some("refs/tags/islet"));
    session.toggle_hiding(TAGS, []);
    screen_is(&sink, "no tag after the rules", &bare).await;
    passes_ended(&session).await;
    assert_eq!(screen_now(&sink), bare, "nothing the rules draw is shown");

    session.close_and_wait().await;
}

/// A walk reads which tag it starts from as it sets off: one the tag was
/// taken off from while it was out lands with that tag's rows, which the
/// screen then lays off again (`RepoSession::draw_shown_if_moved`).
// `worker_threads = 2`: the hook below parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_walk_out_for_what_was_taken_off_since_is_drawn_over() {
    let r = islet_repo();
    let (sink, session) = r.shut().await;
    session.set_recording(Recording::WithBackground);
    let walk_started = |e: &SessionEvent| matches!(e, SessionEvent::CommandStarted { display, .. } if display.contains(" log "));
    // The walk `islet` asks for, held once it has read its starts.
    let release = sink.park_once("the shown tag's walk", walk_started);
    session.show_hidden(Some("refs/tags/islet"));
    sink.wait_for("the tag's walk parked", |evs| {
        evs.iter().any(walk_started).then_some(())
    })
    .await;
    // Another tag put up meanwhile, on a row there: a chip, drawn at once.
    session.show_hidden(Some("refs/tags/onmain"));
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

/// What a click showed stays through a press on an eye that is not about it
/// — the history is still on it —, and goes by one that is: its section's,
/// turned whichever way.
#[tokio::test(flavor = "multi_thread")]
async fn a_press_on_another_eye_leaves_what_a_click_showed() {
    let r = islet_repo();
    let (sink, session) = r.shut().await;
    session.show_hidden(Some("refs/tags/islet"));
    session.reading_at(Some(oid(&r.islet)));
    screen_is(&sink, "the tag shown", &r.with_islet("islet")).await;
    passes_ended(&session).await;

    session.toggle_hiding("stashes/", []);
    session.toggle_hiding("refs/heads/aside", []);
    passes_ended(&session).await;
    assert_eq!(screen_now(&sink), r.with_islet("islet"));

    session.toggle_hiding(TAGS, []);
    passes_ended(&session).await;
    session.toggle_hiding(TAGS, []);
    passes_ended(&session).await;
    assert_eq!(screen_now(&sink), r.bare());
    session.close_and_wait().await;
}

/// The tag shown goes on under its new name when it is renamed here, and
/// goes when it is deleted: one made again by that name is not the one a
/// click put up.
#[tokio::test(flavor = "multi_thread")]
async fn the_shown_tag_follows_its_rename_and_goes_with_its_delete() {
    let r = islet_repo();
    let (sink, session) = r.shut().await;
    session.show_hidden(Some("refs/tags/islet"));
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

/// One gone by any road goes with its name — here a branch a remote was
/// asked to let go of, which no write of this repository names (`git fetch
/// --prune` outside): fetched again, it is not the one a click put up.
#[tokio::test(flavor = "multi_thread")]
async fn one_gone_outside_is_not_shown_when_it_is_back() {
    let mut repo = TestRepo::init();
    let base = repo.commit_file_id("f.txt", "0\n", "base");
    repo.git(&["switch", "--create", "aside"]);
    let far = repo.commit_file_id("t.txt", "t\n", "far work");
    repo.git(&["switch", "main"]);
    repo.git(&["branch", "-D", "aside"]);
    let full = "refs/remotes/origin/topic";
    repo.git(&["update-ref", full, &far]);

    let (sink, session, _) = open_hiding(&repo, &["refs/remotes/origin/"]);
    sink.opened_graph(&session, 1).await;
    session.show_hidden(Some(full));
    session.reading_at(Some(oid(&far)));
    let with_it = screen(&[(&far, &["origin/topic"]), (&base, &["main"])]);
    screen_is(&sink, "the remote branch", &with_it).await;
    passes_ended(&session).await;

    for back in [false, true] {
        if back {
            repo.git(&["update-ref", full, &far]);
        } else {
            repo.git(&["update-ref", "-d", full]);
        }
        poll_landed(&session).await;
        passes_ended(&session).await;
        assert_eq!(screen_now(&sink), screen(&[(&base, &["main"])]));
    }
    session.close_and_wait().await;
}

/// What a click showed goes with its session, the book of rules staying: a
/// landing the closed one was still judging takes nothing off the next, and
/// the one after opens on no click.
#[tokio::test]
async fn what_a_click_showed_goes_with_its_session() {
    let r = islet_repo();
    let (sink, closing, rules) = open_hiding(&r.repo, &[TAGS]);
    let click = |session: &TestSession| session.show_hidden(Some("refs/tags/onmain"));
    sink.opened_graph(&closing, 1).await;
    click(&closing);
    passes_ended(&closing).await;

    // One thread: what this sets off is not run before the next wait.
    closing.reading_at(None);
    closing.close();
    let (sink, next) = open_by(&r.repo.path, &rules);
    click(&next);
    closing.close_and_wait().await;
    sink.opened_graph(&next, 1).await;
    passes_ended(&next).await;
    assert_eq!(screen_now(&sink), r.with_onmain());
    next.close_and_wait().await;

    let (sink, last) = open_by(&r.repo.path, &rules);
    sink.opened_graph(&last, 1).await;
    passes_ended(&last).await;
    assert_eq!(screen_now(&sink), r.bare());
    last.close_and_wait().await;
}

/// A branch and a stash entry the rules hide come the same way a tag does,
/// each with the commits only it reaches. The history lands on each as it is
/// clicked, ahead of the walk that gives it a row: the landing keeps what
/// the click put there.
#[tokio::test(flavor = "multi_thread")]
async fn a_hidden_branch_and_a_hidden_stash_come_as_a_tag_does() {
    let mut repo = TestRepo::init();
    let base = repo.commit_file_id("f.txt", "0\n", "base");
    repo.git(&["switch", "--create", "topic"]);
    let topic = repo.commit_file_id("t.txt", "t\n", "topic work");
    repo.git(&["switch", "main"]);
    repo.write_file("f.txt", "1\n");
    repo.git(&["stash", "push"]);
    let stash = repo.git(&["rev-parse", "stash@{0}"]);

    let (sink, session) = open_unawaited(&repo);
    sink.opened_graph(&session, 3).await;
    session.toggle_hiding("refs/heads/", []);
    session.toggle_hiding("stashes/", []);
    let bare = screen(&[(&base, &["main"])]);
    screen_is(&sink, "only where HEAD is", &bare).await;

    let click = |key: &str, at: &str| {
        session.show_hidden(Some(key));
        session.reading_at(Some(oid(at)));
    };
    click("refs/heads/topic", &topic);
    passes_ended(&session).await;
    let with_topic = screen(&[(&topic, &["topic"]), (&base, &["main"])]);
    assert_eq!(screen_now(&sink), with_topic);

    click(&format!("stashes/{stash}"), &stash);
    passes_ended(&session).await;
    let with_stash = screen(&[(&stash, &[]), (&base, &["main"])]);
    assert_eq!(screen_now(&sink), with_stash, "the stash in its place");
    session.reading_at(Some(oid(&base)));
    screen_is(&sink, "gone once the history left it", &bare).await;

    session.close_and_wait().await;
}
