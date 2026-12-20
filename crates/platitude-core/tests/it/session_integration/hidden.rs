//! What a repository keeps off its graph (`platitude_core::hiding`): what
//! the walk leaves out, the chips that go with it, where the reader stands
//! drawn all the same, and the published mark a hidden remote branch still
//! gives the rows it reaches; and the rules going by what each listing has —
//! with a rename, and gone with what is gone.

use std::sync::Arc;

use crate::support::TestRepo;
use crate::support::graph::replay_screen;
use crate::support::oid;
use crate::support::remote::origin_and_clone;
use crate::support::rename_held::renamed_past_listings;
use crate::support::screen::{passes_ended, screen, screen_is, screen_now};
use crate::support::session::{
    CaptureSink, TestSession, open_by, open_hiding, open_unawaited, open_with_doors_by,
    poll_landed, write_answer, write_settled,
};
use crate::support::wait::bounded;
use platitude_core::hiding::{BRANCHES, Hiding, REMOTES, STASHES, TAGS, WORKTREES};
use platitude_core::session::{
    NameWrite, PassStep, Recording, RefreshOutcome, RuleBook, SessionEvent, StashWrite, TreeWrite,
    same_path_key,
};
use platitude_core::worktrees::renamed_worktree_path;

/// The eye of each of `keys` pressed.
fn press(session: &TestSession, keys: &[&str]) {
    for key in keys {
        session.toggle_hiding(key, []);
    }
}

/// A branch `name` off main with one commit of its own, which it answers.
fn branch_on_main(repo: &mut TestRepo, name: &str) -> String {
    repo.git(&["switch", "--create", name, "main"]);
    let at = repo.commit_file_id(&name.replace('/', "-"), "x\n", name);
    repo.git(&["switch", "main"]);
    at
}

/// A folder hidden takes out every commit only its branches reach, with
/// their chips, and a branch that arrives in it later with them. One of
/// them shown again ends the folder: the others stay out one by one, and
/// what arrives from then on is drawn.
#[tokio::test(flavor = "multi_thread")]
async fn a_hidden_folder_takes_later_arrivals_until_one_in_it_is_shown() {
    let mut repo = TestRepo::init();
    let base = repo.commit_file_id("f.txt", "0\n", "base");
    let a = branch_on_main(&mut repo, "feature/a");
    branch_on_main(&mut repo, "feature/b");

    let (sink, session) = open_unawaited(&repo);
    sink.opened_graph(&session, 3).await;
    press(&session, &["refs/heads/feature/"]);
    let bare = screen(&[(&base, &["main"])]);
    screen_is(&sink, "the graph without the folder", &bare).await;

    branch_on_main(&mut repo, "feature/c");
    poll_landed(&session).await;
    passes_ended(&session).await;
    assert_eq!(screen_now(&sink), bare, "what arrived in it is hidden too");

    let listed = [
        "refs/heads/feature/a",
        "refs/heads/feature/b",
        "refs/heads/feature/c",
    ];
    session.toggle_hiding(
        "refs/heads/feature/a",
        listed.into_iter().chain(["refs/heads/main"]),
    );
    let with_a = screen(&[(&a, &["feature/a"]), (&base, &["main"])]);
    screen_is(&sink, "feature/a alone", &with_a).await;
    let d = branch_on_main(&mut repo, "feature/d");
    let with_d = screen(&[
        (&a, &["feature/a"]),
        (&d, &["feature/d"]),
        (&base, &["main"]),
    ]);
    poll_landed(&session).await;
    screen_is(&sink, "and what arrives after", &with_d).await;
    session.close_and_wait().await;
}

/// Everything hidden, the graph is the history HEAD is on, with the chip of
/// its branch: that of whichever branch HEAD is on, a hidden one switched to
/// included, the one left behind gone.
#[tokio::test(flavor = "multi_thread")]
async fn where_head_is_is_drawn_whatever_is_hidden() {
    let mut repo = TestRepo::init();
    let base = repo.commit_file_id("f.txt", "0\n", "base");
    repo.git(&["tag", "v1"]);
    repo.git(&["switch", "--create", "feature/b"]);
    let b = repo.commit_file_id("b.txt", "b\n", "on b");
    repo.git(&["switch", "--create", "feature/a", "main"]);
    let a = repo.commit_file_id("a.txt", "a\n", "on a");

    let every = [BRANCHES, REMOTES, WORKTREES, STASHES, TAGS];
    let (sink, session, _) = open_hiding(&repo, &every);
    sink.opened_graph(&session, 2).await;
    let on_a = screen(&[(&a, &["feature/a"]), (&base, &[])]);
    assert_eq!(
        screen_now(&sink),
        on_a,
        "the opening takes the rules it finds"
    );

    repo.git(&["switch", "feature/b"]);
    poll_landed(&session).await;
    let on_b = screen(&[(&b, &["feature/b"]), (&base, &[])]);
    screen_is(&sink, "the branch switched to", &on_b).await;
    session.close_and_wait().await;
}

/// Hidden stashes and worktrees leave with what only they hold: the entry's
/// row, the commit a worktree on no branch stands on with its chip, and the
/// uncommitted row of a worktree. Each shown again comes back. What was read
/// of the worktree stays — hidden, it still holds its work
/// (`RepoSession::carries_work`, what `worktree remove` greys on) until a
/// reading finds it clean.
#[tokio::test(flavor = "multi_thread")]
async fn hidden_stashes_and_worktrees_leave_the_graph() {
    let mut repo = TestRepo::init();
    let base = repo.commit_file_id("f.txt", "0\n", "base");
    repo.write_file("f.txt", "1\n");
    repo.git(&["stash", "push"]);
    let stash = repo.git(&["rev-parse", "stash@{0}"]);
    let spike = repo.path.with_file_name("spike");
    repo.git(&["worktree", "add", "--detach", &spike.to_string_lossy()]);
    repo.git_in(&spike, &["commit", "--allow-empty", "-m", "spike work"]);
    let loose = repo.git_in(&spike, &["rev-parse", "HEAD"]);
    std::fs::write(spike.join("new.txt"), "u\n").expect("a file in the worktree");

    let (sink, session) = open_unawaited(&repo);
    sink.opened_graph(&session, 4).await;
    let all = screen(&[(&stash, &[]), (&loose, &["spike"]), (&base, &["main"])]);
    assert_eq!(screen_now(&sink), all);
    assert_eq!(uncommitted_rows(&sink), 1);

    let spike_path = spike.to_string_lossy();
    assert!(session.carries_work(&spike_path), "drawn, its work is read");
    let tree = format!("{WORKTREES}{}", same_path_key(&spike_path));
    press(&session, &[STASHES, &tree]);
    let bare = screen(&[(&base, &["main"])]);
    screen_is(&sink, "neither on the graph", &bare).await;
    passes_ended(&session).await;
    assert_eq!(uncommitted_rows(&sink), 0);
    assert!(
        session.carries_work(&spike_path),
        "hidden, it still holds its work"
    );
    assert!(
        !session.carries_work(&repo.path.to_string_lossy()),
        "this window's own tree is no other worktree's reading"
    );

    // A click on its row puts the worktree there past the rules.
    session.show_hidden(Some(&tree));
    let with_spike = screen(&[(&loose, &["spike"]), (&base, &["main"])]);
    screen_is(&sink, "the worktree alone", &with_spike).await;
    session.reading_at(Some(oid(&loose)));
    passes_ended(&session).await;
    assert_eq!(screen_now(&sink), with_spike, "the history is on it");
    assert_eq!(uncommitted_rows(&sink), 1);
    session.reading_at(Some(oid(&base)));
    screen_is(&sink, "gone once the history left it", &bare).await;
    passes_ended(&session).await;
    assert_eq!(uncommitted_rows(&sink), 0);

    press(&session, &[&tree]);
    screen_is(&sink, "the worktree back", &with_spike).await;
    passes_ended(&session).await;
    assert_eq!(uncommitted_rows(&sink), 1);
    press(&session, &[STASHES]);
    screen_is(&sink, "and the entry", &all).await;

    press(&session, &[&tree]);
    std::fs::remove_file(spike.join("new.txt")).expect("the file taken back out");
    drop(session.refresh_carried());
    bounded(
        "the pass over the worktrees",
        session.wait_for_carried_pass(),
    )
    .await;
    assert!(
        !session.carries_work(&spike_path),
        "read clean, hidden, it holds none"
    );
    session.close_and_wait().await;
}

fn uncommitted_rows(sink: &CaptureSink) -> usize {
    let rows = replay_screen(&sink.events.lock().expect("the events"));
    rows.values().filter(|row| row.oid_hex.is_empty()).count()
}

/// A remote's `HEAD` names one of its branches again: hidden alone, that
/// branch is not walked through the other name.
#[tokio::test(flavor = "multi_thread")]
async fn a_hidden_remote_branch_is_not_back_by_its_remotes_head() {
    let (_bare, mut work) = origin_and_clone();
    let root = work.git(&["rev-parse", "HEAD"]);
    work.commit_file("t.txt", "1\n", "over there");
    work.git(&["push", "origin", "main"]);
    work.git(&["reset", "--hard", "HEAD~1"]);
    work.git(&["remote", "set-head", "origin", "main"]);

    let (sink, session) = open_unawaited(&work);
    sink.opened_graph(&session, 2).await;
    press(&session, &["refs/remotes/origin/main"]);
    let bare = screen(&[(&root, &["main"])]);
    screen_is(&sink, "the commit only it has gone", &bare).await;
    passes_ended(&session).await;
    assert_eq!(screen_now(&sink), bare);
    session.close_and_wait().await;
}

/// One branch shown again in a folder of many leaves a key for each of the
/// rest: more than a command line holds on Windows (32,767 characters), and
/// the walk takes them all.
#[tokio::test(flavor = "multi_thread")]
async fn more_hidden_branches_than_a_command_line_holds() {
    let mut repo = TestRepo::init();
    let base = repo.commit_file_id("f.txt", "0\n", "base");
    let name = |n: u32| format!("refs/heads/bulk/{}-{n}", "x".repeat(60));
    for n in 0..600 {
        let loose = repo.path.join(".git").join(name(n));
        std::fs::create_dir_all(loose.parent().expect("a folder")).expect("the folder");
        std::fs::write(&loose, format!("{base}\n")).expect("the branch");
    }
    let keys: Vec<String> = (1..600).map(name).collect();
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let (sink, session, _) = open_hiding(&repo, &keys);
    sink.opened_graph(&session, 1).await;
    let shown = name(0);
    let shown = shown.strip_prefix(BRANCHES).expect("a branch");
    assert_eq!(screen_now(&sink), screen(&[(&base, &["main", shown])]));
    session.close_and_wait().await;
}

/// With the tags hidden whole a restart is one walk: there is no second one
/// to take them in, nor one for what a hidden branch reaches, which the
/// opening's read (`session::undrawn`). Counted at git: a second that finds
/// the same picture says nothing.
#[tokio::test(flavor = "multi_thread")]
async fn a_restart_with_no_tag_to_draw_walks_once() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "0\n", "base");
    repo.git(&["tag", "v1"]);
    branch_on_main(&mut repo, "aside");
    let (sink, session, _) = open_hiding(&repo, &[TAGS, "refs/heads/aside"]);
    sink.opened_graph(&session, 1).await;
    let from = opening_over(&sink, &session).await;
    session.restart_log();
    passes_ended(&session).await;
    assert_eq!(walks_since(&sink, from), 1);
    session.close_and_wait().await;
}

/// The walks git was asked for from event `from` on.
fn walks_since(sink: &CaptureSink, from: usize) -> usize {
    let ran = sink.commands_since(from);
    ran.iter().filter(|ran| ran.contains("log -z")).count()
}

/// A remote hidden whole is walked no more, but a commit only it has is
/// still published: here `topic` stands one behind `origin/topic`, whose tip
/// the walk no longer reads, and the rewrite warnings read the mark off the
/// row (`session::published`). `rev-list --not --remotes` is the reference,
/// as in `session_integration::published`.
#[tokio::test(flavor = "multi_thread")]
async fn a_hidden_remote_branch_still_marks_what_it_has() {
    let (_bare, mut work) = origin_and_clone();
    work.git(&["switch", "--create", "topic"]);
    let behind = work.commit_file_id("t.txt", "1\n", "topic one");
    work.commit_file_id("t.txt", "2\n", "topic two");
    work.git(&["push", "origin", "topic"]);
    work.git(&["reset", "--hard", "HEAD~1"]);
    work.git(&["switch", "main"]);
    let published = work.git(&[
        "rev-list",
        "--count",
        &format!("{behind}^!"),
        "--not",
        "--remotes",
    ]);
    assert_eq!(published, "0", "the fixture: a remote has `topic one`");

    let (sink, session, _) = open_hiding(&work, &["refs/remotes/origin/"]);
    // The root main stands on, and `topic one`: `topic two` is only over
    // there.
    sink.opened_graph(&session, 2).await;
    let rows = crate::support::replay_rows(&sink.events.lock().unwrap());
    let row = rows
        .values()
        .filter_map(|row| row.commit())
        .find(|commit| commit.oid.to_hex() == behind)
        .expect("topic's commit is drawn");
    assert!(
        row.published,
        "only the hidden `origin/topic` has it, and it still says so"
    );
    assert!(
        !rows
            .values()
            .filter_map(|row| row.commit())
            .any(|commit| commit.subject == "topic two"),
        "the hidden remote branch's own commit is not walked"
    );
    session.close_and_wait().await;
}

/// What is gone takes its rule with it as the listing without it lands, a
/// folder's staying for what comes into it, and the walk behind that listing
/// is the only one: it goes by the rules as they were left.
#[tokio::test(flavor = "multi_thread")]
async fn a_rule_goes_with_what_it_named_and_a_folders_stays() {
    let mut repo = TestRepo::init();
    let base = repo.commit_file_id("f.txt", "0\n", "base");
    for branch in ["gone", "feature/a", "kept"] {
        branch_on_main(&mut repo, branch);
    }
    repo.git(&["tag", "t-gone"]);
    repo.write_file("f.txt", "1\n");
    repo.git(&["stash", "push"]);
    let stash = repo.git(&["rev-parse", "stash@{0}"]);
    let spike = repo.path.with_file_name("spike-gone");
    let at = spike.to_string_lossy().into_owned();
    repo.git(&["worktree", "add", "--detach", &at]);
    let tree = repo.git_in(&spike, &["rev-parse", "--show-toplevel"]);

    let stash = format!("{STASHES}{stash}");
    let tree = format!("{WORKTREES}{}", same_path_key(&tree));
    let hidden = [
        "refs/heads/gone",
        "refs/heads/feature/",
        "refs/heads/kept",
        "refs/tags/t-gone",
        &stash,
        &tree,
    ];
    let (sink, session, rules) = open_hiding(&repo, &hidden);
    sink.opened_graph(&session, 1).await;
    let from = opening_over(&sink, &session).await;
    assert_eq!(*rules.hiding(), Hiding::from_keys(hidden), "all stand");

    repo.git(&["branch", "-D", "gone", "feature/a"]);
    repo.git(&["tag", "-d", "t-gone"]);
    repo.git(&["stash", "drop"]);
    repo.git(&["worktree", "remove", &at]);
    session.refresh_quick();
    let left = Hiding::from_keys(["refs/heads/feature/", "refs/heads/kept"]);
    sink.wait_for("the listings without them", |events| {
        let listed = |what: fn(&SessionEvent) -> bool| events[from..].iter().any(what);
        (listed(|e| matches!(e, SessionEvent::RefsLoaded { .. }))
            && listed(|e| matches!(e, SessionEvent::StashesLoaded { .. }))
            && listed(|e| matches!(e, SessionEvent::WorktreesLoaded { .. })))
        .then_some(())
    })
    .await;
    assert_eq!(*rules.hiding(), left, "the rules go ahead of the word");
    bounded("the reads", session.wait_for_snapshot_reads()).await;
    passes_ended(&session).await;
    assert_eq!(walks_since(&sink, from), 1);
    assert_eq!(screen_now(&sink), screen(&[(&base, &["main"])]));
    session.close_and_wait().await;
}

/// Every read the opening started over, and the background ones recorded
/// from the event answered on.
async fn opening_over(sink: &CaptureSink, session: &TestSession) -> usize {
    sink.opening_settled(session).await;
    bounded(
        "the other worktrees' reads",
        session.wait_for_carried_pass(),
    )
    .await;
    bounded("the snapshot reads", session.wait_for_snapshot_reads()).await;
    passes_ended(session).await;
    session.set_recording(Recording::WithBackground);
    sink.events.lock().expect("the events").len()
}

/// Rules another session on the repository moved are the next poll's to draw
/// here, and it answers as the walk they take does. Asked for once: one that
/// fails is not put again by every poll after it. Nor by any where a stream
/// stopped short, which left no graph to bring to them.
#[tokio::test(flavor = "multi_thread")]
async fn rules_moved_elsewhere_are_drawn_once() {
    let mut repo = TestRepo::init();
    let base = repo.commit_file_id("f.txt", "0\n", "base");
    let side = branch_on_main(&mut repo, "side");
    let key = "refs/heads/side";
    let rules = RuleBook::new(Arc::new(Hiding::from_keys([key])));
    let (sink, session, doors) = open_with_doors_by(&repo, &rules);
    opening_over(&sink, &session).await;
    let (beside_sink, beside) = open_by(&repo.path, &rules);
    opening_over(&beside_sink, &beside).await;
    let poll = || bounded("the poll", session.refresh_poll_tracked().outcome());

    doors.fail_every_pass(PassStep::Swapping);
    press(&beside, &[key]);
    assert_eq!(poll().await, RefreshOutcome::Failed);
    assert_eq!(poll().await, RefreshOutcome::Unchanged);

    doors.stop_failing();
    press(&beside, &[key]);
    assert_eq!(poll().await, RefreshOutcome::Unchanged, "off it as it was");
    press(&beside, &[key]);
    assert_eq!(poll().await, RefreshOutcome::Changed);
    let whole = screen(&[(&side, &["side"]), (&base, &["main"])]);
    assert_eq!(screen_now(&sink), whole);

    doors.fail_every_pass(PassStep::Streaming);
    session.restart_log();
    passes_ended(&session).await;
    press(&beside, &[key]);
    assert_eq!(poll().await, RefreshOutcome::Unchanged);
    beside.close_and_wait().await;
    session.close_and_wait().await;
}

/// A hidden branch renamed in a terminal stays hidden, as one renamed here
/// does: the listing that finds the rename moves the rule ahead of its walk.
#[tokio::test(flavor = "multi_thread")]
async fn a_hidden_branch_renamed_outside_stays_hidden() {
    let mut repo = TestRepo::init();
    let base = repo.commit_file_id("f.txt", "0\n", "base");
    branch_on_main(&mut repo, "old");
    let (sink, session, rules) = open_hiding(&repo, &["refs/heads/old"]);
    sink.opened_graph(&session, 1).await;
    opening_over(&sink, &session).await;

    repo.git(&["branch", "-m", "old", "new"]);
    poll_landed(&session).await;
    passes_ended(&session).await;
    assert_eq!(*rules.hiding(), Hiding::from_keys(["refs/heads/new"]));
    assert_eq!(screen_now(&sink), screen(&[(&base, &["main"])]));
    session.close_and_wait().await;
}

/// One read while git has it by neither name stays hidden too: the listing
/// that lost it is not the one the rules go by.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_hidden_branch_read_midway_of_its_rename_stays_hidden() {
    let mut repo = TestRepo::init();
    let base = repo.commit_file_id("f.txt", "0\n", "base");
    branch_on_main(&mut repo, "old");
    let (sink, session, rules) = open_hiding(&repo, &["refs/heads/old"]);
    sink.opened_graph(&session, 1).await;
    opening_over(&sink, &session).await;

    renamed_past_listings(&repo, &sink, ("old", "new"), 1).await;
    poll_landed(&session).await;
    passes_ended(&session).await;
    assert_eq!(*rules.hiding(), Hiding::from_keys(["refs/heads/new"]));
    assert_eq!(screen_now(&sink), screen(&[(&base, &["main"])]));
    session.close_and_wait().await;
}

/// A hidden branch, tag, stash entry and worktree renamed here stay hidden:
/// each rule goes with the name, and the graph does not move.
#[tokio::test(flavor = "multi_thread")]
async fn a_rename_takes_its_rule_with_it() {
    let mut repo = TestRepo::init();
    let base = repo.commit_file_id("f.txt", "0\n", "base");
    branch_on_main(&mut repo, "old");
    let tagged = branch_on_main(&mut repo, "lone");
    repo.git(&["tag", "t-old", &tagged]);
    repo.git(&["branch", "-D", "lone"]);
    repo.write_file("f.txt", "1\n");
    repo.git(&["stash", "push"]);
    let stash = repo.git(&["rev-parse", "stash@{0}"]);
    let spike = repo.path.with_file_name("spike-old");
    repo.git(&["worktree", "add", "--detach", &spike.to_string_lossy()]);
    repo.git_in(&spike, &["commit", "--allow-empty", "-m", "spike work"]);
    // As git spells it, which is how a row names it.
    let from = repo.git_in(&spike, &["rev-parse", "--show-toplevel"]);
    let to = renamed_worktree_path(&from, "spike-new");
    let tree = |at: &str| format!("{WORKTREES}{}", same_path_key(at));

    let hidden = [
        "refs/heads/old",
        "refs/tags/t-old",
        &format!("{STASHES}{stash}"),
        &tree(&from),
    ];
    let (sink, session, rules) = open_hiding(&repo, &hidden);
    sink.opened_graph(&session, 1).await;
    let bare = screen(&[(&base, &["main"])]);
    assert_eq!(screen_now(&sink), bare);

    let asked = [
        session.submit(NameWrite::RenameBranch {
            from: "old".into(),
            to: "new".into(),
            force: false,
        }),
        session.submit(NameWrite::RenameTag {
            from: "t-old".into(),
            to: "t-new".into(),
        }),
        session.submit(StashWrite::Rename {
            oid: oid(&stash),
            message: "renamed".into(),
        }),
        session.submit(TreeWrite::MoveWorktree {
            from: from.clone(),
            to: to.clone(),
            name: "spike-new".into(),
        }),
    ];
    for asked in asked {
        let id = asked.expect("accepted").id;
        assert_eq!(write_answer(&sink, id).await, None, "git renamed it");
        write_settled(&sink, id).await;
    }
    passes_ended(&session).await;

    let stash = repo.git(&["rev-parse", "stash@{0}"]);
    let keys = [
        "refs/heads/new".to_string(),
        "refs/tags/t-new".to_string(),
        format!("{STASHES}{stash}"),
        tree(&to),
    ];
    let want = Hiding::from_keys(keys.iter().map(String::as_str));
    assert_eq!(*rules.hiding(), want, "each rule under the new name");
    assert_eq!(screen_now(&sink), bare, "and nothing came onto the graph");
    session.close_and_wait().await;
}
