//! Moving off a dirty tree: what the move carries across, and what the
//! stash keeps hold of when it cannot. git's own refusal of a plain move
//! while an operation stands is in [`periodic`].

use crate::support::session::{CaptureSink, opened, write_answer, write_result};
use crate::support::{TestRepo, oid};
use platitude_core::OperationKind;
use platitude_core::session::SessionEvent;
use platitude_core::session::{StashWrite, TreeWrite};

/// A move still refused once the tree has been emptied puts the work back,
/// and git's first refusal is what comes out.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_nothing_can_unblock_puts_the_stashed_work_back() {
    let mut repo = TestRepo::init();
    repo.commit_file("x.txt", "base\n", "root");
    repo.git(&["switch", "-c", "other"]);
    repo.commit_file("x.txt", "theirs\n", "other");
    repo.git(&["switch", "main"]);
    // Hidden from status and the stash, yet git will not write over it.
    repo.write_file("x.txt", "mine\n");
    repo.git(&["update-index", "--skip-worktree", "--", "x.txt"]);
    repo.write_file("left.txt", "mine too\n");

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::Checkout {
            target: platitude_core::branch::CheckoutTarget::Branch {
                name: "other".into(),
            },
        })
        .expect("accepted");
    let error = write_result(&sink, OperationKind::Checkout).await;
    assert!(
        error.is_some_and(|e| e.contains("would be overwritten")),
        "git's first refusal is the one worth reporting"
    );

    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "main");
    assert!(
        repo.git(&["stash", "list"]).is_empty(),
        "the entry went back where it came from"
    );
    assert_eq!(
        std::fs::read_to_string(repo.path.join("left.txt")).unwrap(),
        "mine too\n",
        "the work is where it was before the refused move"
    );
    session.close_and_wait().await;
}

/// Two branches that disagree about `both.txt`, HEAD on `main`.
fn colliding_branches() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.commit_file("both.txt", "base\n", "root");
    repo.git(&["switch", "-c", "other"]);
    repo.commit_file("both.txt", "theirs\n", "other");
    repo.git(&["switch", "main"]);
    repo
}

/// A move git refuses is made the long way round, with nothing asked:
/// stash, switch, put back (デザイン規約 §未コミット変更がある状態での移動).
#[tokio::test(flavor = "multi_thread")]
async fn a_move_git_refuses_goes_round_through_a_stash() {
    let mut repo = TestRepo::init();
    repo.commit_file("both.txt", "l1\nl2\nl3\nl4\nl5\n", "root");
    repo.git(&["switch", "-c", "other"]);
    repo.commit_file("both.txt", "l1-THEIRS\nl2\nl3\nl4\nl5\n", "other");
    repo.git(&["switch", "main"]);
    // Collides with `other`, so the plain switch is refused — but on
    // another line, so the restore merges cleanly.
    repo.write_file("both.txt", "l1\nl2\nl3\nl4\nl5-MINE\n");

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::Checkout {
            target: platitude_core::branch::CheckoutTarget::Branch {
                name: "other".into(),
            },
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Checkout).await, None);

    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "other");
    assert_eq!(
        std::fs::read_to_string(repo.path.join("both.txt")).unwrap(),
        "l1-THEIRS\nl2\nl3\nl4\nl5-MINE\n",
        "both sides of the file survived"
    );
    assert!(
        repo.git(&["stash", "list"]).is_empty(),
        "a clean restore takes the stash with it"
    );
    session.close_and_wait().await;
}

/// When the sides cannot be combined, git leaves the markers and keeps the
/// stash, and both are the answer asked for: the work is across, waiting
/// to be settled, and still recoverable from the stash.
#[tokio::test(flavor = "multi_thread")]
async fn a_conflicting_carry_leaves_the_stash_as_the_way_back() {
    let mut repo = colliding_branches();
    repo.write_file("both.txt", "mine\n");
    repo.git(&["add", "--", "both.txt"]);

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::Checkout {
            target: platitude_core::branch::CheckoutTarget::Branch {
                name: "other".into(),
            },
        })
        .expect("accepted");
    assert_eq!(
        write_result(&sink, OperationKind::Checkout).await,
        None,
        "a conflict is the outcome that was asked for, not an error"
    );

    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "other");
    let both = std::fs::read_to_string(repo.path.join("both.txt")).unwrap();
    assert!(both.contains("<<<<<<<") && both.contains("mine"), "{both}");
    assert!(
        repo.git(&["status", "--porcelain=v2"]).contains("u UU"),
        "left unmerged for the merge tool"
    );
    assert_eq!(
        repo.git(&["stash", "list"]).lines().count(),
        1,
        "the entry stays, so the work exists outside the marked-up file"
    );
    session.close_and_wait().await;
}

/// The carried work conflicts where it comes back, and a recorded
/// resolution settles it (`rerere.autoupdate`): git stages it, leaves
/// nothing unmerged and puts the untracked files back, yet answers 1 and
/// keeps the entry. The move and the restore landed — no failure.
#[tokio::test(flavor = "multi_thread")]
async fn a_carry_a_recorded_resolution_settles_is_a_landing() {
    let mut repo = colliding_branches();
    repo.git(&["config", "rerere.enabled", "true"]);
    repo.git(&["config", "rerere.autoupdate", "true"]);
    // The resolution, recorded off the same conflict a merge makes.
    repo.git(&["switch", "-q", "-c", "mine"]);
    repo.commit_file("both.txt", "mine\n", "mine");
    repo.git(&["switch", "-q", "other"]);
    repo.git_expect_failure(&["merge", "mine"]);
    repo.write_file("both.txt", "resolved\n");
    repo.git(&["rerere"]);
    repo.git(&["merge", "--abort"]);
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["branch", "-q", "-D", "mine"]);
    repo.write_file("both.txt", "mine\n");
    repo.write_file("u.txt", "untracked\n");

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::Checkout {
            target: platitude_core::branch::CheckoutTarget::Branch {
                name: "other".into(),
            },
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Checkout).await, None);

    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "other");
    assert_eq!(
        std::fs::read_to_string(repo.path.join("both.txt")).unwrap(),
        "resolved\n"
    );
    assert_eq!(
        std::fs::read_to_string(repo.path.join("u.txt")).unwrap(),
        "untracked\n"
    );
    assert_eq!(
        repo.git(&["stash", "list"]).lines().count(),
        1,
        "kept, as git keeps an entry whose restore conflicted"
    );
    session.close_and_wait().await;
}

/// Somebody else's entry sits at `stash@{0}` when the move begins; the
/// carry may put back only its own, or unasked-for work lands in the tree.
#[tokio::test(flavor = "multi_thread")]
async fn a_carry_leaves_other_stashes_alone() {
    let mut repo = colliding_branches();
    repo.write_file("both.txt", "parked work\n");
    repo.git(&["stash", "push", "-m", "parked"]);
    repo.write_file("both.txt", "mine\n");

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::Checkout {
            target: platitude_core::branch::CheckoutTarget::Branch {
                name: "other".into(),
            },
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Checkout).await, None);

    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "other");
    let list = repo.git(&["stash", "list"]);
    assert!(
        list.contains("parked"),
        "the parked entry was not ours to pop: {list}"
    );
    session.close_and_wait().await;
}

/// The commits the stash list holds, newest first.
fn listed(repo: &mut TestRepo) -> Vec<String> {
    repo.git(&["stash", "list", "--format=%H"])
        .lines()
        .map(str::to_string)
        .collect()
}

/// `main` dirty on a line `other` leaves alone, so the switch to `other` goes
/// round through a stash and the work comes back cleanly; answers what a
/// carry of it puts back.
fn carried_across() -> (TestRepo, &'static str) {
    let mut repo = TestRepo::init();
    repo.commit_file("both.txt", "l1\nl2\nl3\nl4\nl5\n", "root");
    repo.git(&["switch", "-c", "other"]);
    repo.commit_file("both.txt", "l1-THEIRS\nl2\nl3\nl4\nl5\n", "other");
    repo.git(&["switch", "main"]);
    repo.commit_file("main.txt", "m\n", "main work");
    repo.write_file("both.txt", "l1\nl2\nl3\nl4\nl5-MINE\n");
    (repo, "l1-THEIRS\nl2\nl3\nl4\nl5-MINE\n")
}

/// The switch to `other`, and what it answered: git's error and the
/// report's kind.
async fn switched_to_other(
    repo: &TestRepo,
    arm: impl FnOnce(&std::sync::Arc<CaptureSink>),
) -> (Option<String>, Option<platitude_core::report::ReportKind>) {
    let (sink, session) = opened(repo).await;
    arm(&sink);
    let id = session
        .submit(TreeWrite::Checkout {
            target: platitude_core::branch::CheckoutTarget::Branch {
                name: "other".into(),
            },
        })
        .map(|asked| asked.id)
        .expect("accepted");
    let answer = sink
        .wait_for("the switch's answer", |evs| {
            evs.iter().find_map(|e| match e {
                SessionEvent::WriteFinished {
                    id: got,
                    error,
                    report,
                    ..
                } if *got == id => Some((error.clone(), report.as_ref().map(|r| r.kind))),
                _ => None,
            })
        })
        .await;
    session.close_and_wait().await;
    answer
}

/// Whether `event` is the carry's own `stash push` coming to an end.
fn pushed(started: &std::sync::Mutex<Option<u64>>, event: &SessionEvent) -> bool {
    match event {
        SessionEvent::CommandStarted { id, display, .. } if display.contains("stash push") => {
            *started.lock().unwrap() = Some(*id);
            false
        }
        SessionEvent::CommandFinished { id, .. } => *started.lock().unwrap() == Some(*id),
        _ => false,
    }
}

/// Another program stores a stash entry of its own — made on another
/// commit — the moment the carry's push has made one, before the carry
/// reads the list again: the carry tells its own entry by the mark it
/// committed it under, puts that back after the move, and leaves the other
/// entry where it is.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_entry_stored_beside_the_carrys_own_stays_and_the_carrys_own_comes_back() {
    let (mut repo, back) = carried_across();
    let root = repo.git(&["rev-list", "--max-parents=0", "HEAD"]);
    let dir = repo.path.clone();
    crate::support::exec::beside(
        &dir,
        &["worktree", "add", "-q", "--detach", "../elsewhere", &root],
    );
    let elsewhere = dir.parent().unwrap().join("elsewhere");
    std::fs::write(elsewhere.join("both.txt"), "work elsewhere\n").unwrap();
    let theirs = crate::support::exec::beside(&elsewhere, &["stash", "create", "work elsewhere"]);
    crate::support::exec::beside(&elsewhere, &["checkout", "--", "both.txt"]);
    let stored = theirs.clone();

    let started = std::sync::Mutex::new(None);
    let (error, report) = switched_to_other(&repo, move |sink| {
        sink.hook_once(
            move |e| pushed(&started, e),
            move || {
                crate::support::exec::beside(
                    &elsewhere,
                    &["stash", "store", "-m", "elsewhere", &stored],
                );
            },
        );
    })
    .await;

    assert_eq!((error, report), (None, None));
    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "other");
    let carried = std::fs::read_to_string(repo.path.join("both.txt")).unwrap();
    assert_eq!(carried, back, "the carry's own work came back");
    assert_eq!(listed(&mut repo), vec![theirs], "the other entry stays");
}

/// Another git stashes the work in the way itself — `stash push -u` — the
/// moment before the carry's own push runs, which then finds nothing to
/// stash: the one new entry is no entry of the carry's, so none is put back
/// or dropped. The move goes on over the emptied tree, and the work stays
/// in the other git's entry.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_push_elsewhere_just_before_the_carrys_own_is_not_taken_for_it() {
    let (mut repo, _) = carried_across();
    let dir = repo.path.clone();

    let (error, report) = switched_to_other(&repo, move |sink| {
        sink.around_write_command(
            &["git stash push"],
            move || {
                crate::support::exec::beside(
                    &dir,
                    &["stash", "push", "-u", "-q", "-m", "external"],
                );
            },
            || {},
        );
    })
    .await;

    assert_eq!((error, report), (None, None));
    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "other");
    assert_eq!(
        std::fs::read_to_string(repo.path.join("both.txt")).unwrap(),
        "l1-THEIRS\nl2\nl3\nl4\nl5\n",
        "the work stays in the other git's entry"
    );
    assert_eq!(
        repo.git(&["stash", "list", "--format=%gs"]),
        "On main: external"
    );
}

/// An entry holding the same work on the same commit as the carry's own,
/// stored by another program the moment the push made one: the carry's is
/// the one its push made, whatever the other holds — that one is put back
/// after the move, and the other stays where it is.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_entry_like_the_carrys_own_stored_beside_it_stays_and_the_carrys_own_comes_back() {
    let (mut repo, back) = carried_across();
    let twin = repo.git(&["stash", "create", "the same work"]);
    let stored = twin.clone();
    let dir = repo.path.clone();

    let started = std::sync::Mutex::new(None);
    let (error, report) = switched_to_other(&repo, move |sink| {
        sink.hook_once(
            move |e| pushed(&started, e),
            move || {
                crate::support::exec::beside(&dir, &["stash", "store", "-m", "elsewhere", &stored]);
            },
        );
    })
    .await;

    assert_eq!((error, report), (None, None));
    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "other");
    let carried = std::fs::read_to_string(repo.path.join("both.txt")).unwrap();
    assert_eq!(carried, back, "the carry's own work came back");
    assert_eq!(listed(&mut repo), vec![twin], "the other entry stays");
}

/// Staged work the switch is in the way of, whose staged half git will not
/// put back on `other` (`Conflicts in index`) — and a file another program
/// makes the moment that refusal is asked for: git wrote nothing of the
/// entry, and the file is no part of it, so the work comes back without
/// the split, as where nothing else stood.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_made_as_the_split_is_turned_down_does_not_keep_the_work_in_the_stash() {
    let mut repo = TestRepo::init();
    repo.commit_file("both.txt", "l1\nl2\nl3\nl4\nl5\nl6\nl7\nl8\n", "root");
    repo.git(&["switch", "-q", "-c", "other"]);
    repo.commit_file(
        "both.txt",
        "l1\nl2\nl3-THEIRS\nl4\nl5\nl6\nl7\nl8\n",
        "other",
    );
    repo.git(&["switch", "-q", "main"]);
    repo.write_file("both.txt", "l1\nl2\nl3\nl4\nl5-MINE\nl6\nl7\nl8\n");
    repo.git(&["add", "both.txt"]);
    let made = repo.path.join("made-by-a-build.txt");

    let (error, report) = switched_to_other(&repo, move |sink| {
        sink.around_write_command(
            &["git stash apply --index"],
            move || std::fs::write(made, "built\n").unwrap(),
            || {},
        );
    })
    .await;

    assert_eq!((error, report), (None, None));
    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "other");
    assert_eq!(
        std::fs::read_to_string(repo.path.join("both.txt")).unwrap(),
        "l1\nl2\nl3-THEIRS\nl4\nl5-MINE\nl6\nl7\nl8\n",
        "the work came back"
    );
    assert!(listed(&mut repo).is_empty(), "the carry's entry is gone");
}

/// Untracked files alone carried, one of which the target tracks: git puts
/// the other back and turns that one down, so the restore it began is not
/// tried again without `--index` — no tracked file changed, but a file of
/// the entry's stands untracked as the entry holds it. The move is done,
/// the file with a place came back, and the entry stays for the other.
#[tokio::test(flavor = "multi_thread")]
async fn a_restore_of_untracked_files_alone_begun_is_not_tried_again() {
    let mut repo = TestRepo::init();
    repo.commit_file("seed.txt", "seed\n", "root");
    repo.git(&["switch", "-q", "-c", "other"]);
    repo.commit_file("theirs.txt", "only over there\n", "other");
    repo.git(&["switch", "-q", "main"]);
    repo.write_file("theirs.txt", "mine, uncommitted\n");
    repo.write_file("free.txt", "an untracked file with a place\n");

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::Checkout {
            target: platitude_core::branch::CheckoutTarget::Branch {
                name: "other".into(),
            },
        })
        .expect("accepted");
    let error = write_result(&sink, OperationKind::Checkout)
        .await
        .unwrap_or_default();

    assert!(
        error.contains("untracked"),
        "git's own wording goes through: {error}"
    );
    let applies = sink
        .commands_since(0)
        .into_iter()
        .filter(|command| command.contains("stash apply"))
        .count();
    assert_eq!(applies, 1, "no second apply over what the first put back");
    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "other");
    assert_eq!(
        repo.git(&["ls-files", "--others", "--exclude-standard"]),
        "free.txt"
    );
    assert_eq!(
        std::fs::read_to_string(repo.path.join("theirs.txt")).unwrap(),
        "only over there\n"
    );
    assert_eq!(listed(&mut repo).len(), 1, "the entry stays for theirs.txt");
    session.close_and_wait().await;
}

/// The untracked file the target tracks has nowhere to go, but every
/// tracked change travels anyway, and the entry stays as the way back to
/// the one that did not. git began that restore, so it is not tried again
/// without `--index`: a second apply would meet the files the first put
/// back, and add a refusal of its own to git's.
#[tokio::test(flavor = "multi_thread")]
async fn a_carry_that_cannot_restore_reports_gits_message() {
    let mut repo = TestRepo::init();
    repo.commit_file("seed.txt", "seed\n", "root");
    repo.commit_file("staged.txt", "staged\n", "staged root");
    repo.git(&["switch", "-c", "other"]);
    repo.commit_file("theirs.txt", "only over there\n", "other");
    repo.git(&["switch", "main"]);
    repo.write_file("theirs.txt", "mine, uncommitted\n");
    repo.write_file("free.txt", "an untracked file with a place\n");
    repo.write_file("seed.txt", "seed\nand a tracked edit\n");
    repo.write_file("staged.txt", "staged\nand a staged edit\n");
    repo.git(&["add", "--", "staged.txt"]);

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::Checkout {
            target: platitude_core::branch::CheckoutTarget::Branch {
                name: "other".into(),
            },
        })
        .expect("accepted");
    let error = write_result(&sink, OperationKind::Checkout)
        .await
        .unwrap_or_default();
    assert!(
        error.contains("untracked"),
        "git's own wording goes through"
    );
    assert!(
        !error.contains("would be overwritten"),
        "the refusal is the restore's alone: {error}"
    );
    let applies = sink
        .commands_since(0)
        .into_iter()
        .filter(|command| command.contains("stash apply"))
        .count();
    assert_eq!(applies, 1, "no second apply over what the first put back");
    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "other");
    assert_eq!(
        std::fs::read_to_string(repo.path.join("seed.txt")).unwrap(),
        "seed\nand a tracked edit\n",
        "the tracked edit came across regardless"
    );
    assert_eq!(
        repo.git(&["diff", "--cached", "--name-only"]),
        "staged.txt",
        "the staged edit came back staged"
    );
    assert_eq!(repo.git(&["diff", "--name-only"]), "seed.txt");
    assert_eq!(
        repo.git(&["ls-files", "--others", "--exclude-standard"]),
        "free.txt",
        "the untracked file with a place came back"
    );
    assert_eq!(
        repo.git(&["stash", "list"]).lines().count(),
        1,
        "the entry is the way back to the file that stayed behind"
    );
    session.close_and_wait().await;
}

/// A conflicting pop lands where an apply would have: git keeps the entry
/// (デザイン規約 §変更を退避する).
#[tokio::test(flavor = "multi_thread")]
async fn a_conflicting_pop_keeps_the_entry_and_is_not_a_failure() {
    let mut repo = colliding_branches();
    repo.write_file("both.txt", "mine\n");
    repo.git(&["stash", "push", "-u"]);
    repo.git(&["switch", "other"]);

    let (sink, session) = opened(&repo).await;
    session
        .submit(StashWrite::Pop {
            oid: oid(&repo.git(&["rev-parse", "stash@{0}"])),
        })
        .expect("accepted");
    assert_eq!(
        write_result(&sink, OperationKind::Stash).await,
        None,
        "the restore landed; it just needs settling"
    );

    let both = std::fs::read_to_string(repo.path.join("both.txt")).unwrap();
    assert!(both.contains("<<<<<<<") && both.contains("mine"), "{both}");
    assert!(
        repo.git(&["status", "--porcelain=v2"]).contains("u UU"),
        "left unmerged to be settled"
    );
    assert_eq!(
        repo.git(&["stash", "list"]).lines().count(),
        1,
        "kept, the way an apply would have kept it"
    );
    session.close_and_wait().await;
}

/// git refuses to restore onto an index that already has unmerged paths,
/// and the conflicts left standing are the old ones — so the tree after
/// cannot judge the pop; the tree before decides.
#[tokio::test(flavor = "multi_thread")]
async fn a_pop_refused_by_a_conflicted_tree_is_still_a_failure() {
    let mut repo = colliding_branches();
    repo.git(&["switch", "-c", "mine", "main"]);
    repo.commit_file("both.txt", "ours\n", "mine");
    // An entry that has nothing to do with the conflict below.
    repo.write_file("spare.txt", "parked\n");
    repo.git(&["stash", "push", "-u"]);
    repo.git_expect_failure(&["merge", "other"]);
    assert!(
        repo.git(&["status", "--porcelain=v2"]).contains("u UU"),
        "the merge stopped on a conflict"
    );

    let (sink, session) = opened(&repo).await;
    session
        .submit(StashWrite::Pop {
            oid: oid(&repo.git(&["rev-parse", "stash@{0}"])),
        })
        .expect("accepted");
    let error = write_result(&sink, OperationKind::Stash).await;
    assert!(
        error.is_some(),
        "the refusal is not read as a landed conflict"
    );
    assert_eq!(
        repo.git(&["stash", "list"]).lines().count(),
        1,
        "nothing was restored, so nothing was dropped"
    );
    assert!(!repo.path.join("spare.txt").exists(), "still in the entry");
    session.close_and_wait().await;
}

/// Read the way a conflicting pop is; the entry was staying either way.
#[tokio::test(flavor = "multi_thread")]
async fn a_conflicting_apply_is_not_a_failure_either() {
    let mut repo = colliding_branches();
    repo.write_file("both.txt", "mine\n");
    repo.git(&["stash", "push", "-u"]);
    repo.git(&["switch", "other"]);

    let (sink, session) = opened(&repo).await;
    session
        .submit(StashWrite::Apply {
            oid: oid(&repo.git(&["rev-parse", "stash@{0}"])),
        })
        .expect("accepted");
    assert_eq!(
        write_result(&sink, OperationKind::Stash).await,
        None,
        "the restore landed; it just needs settling"
    );

    let both = std::fs::read_to_string(repo.path.join("both.txt")).unwrap();
    assert!(both.contains("<<<<<<<") && both.contains("mine"), "{both}");
    assert!(
        repo.git(&["status", "--porcelain=v2"]).contains("u UU"),
        "left unmerged to be settled"
    );
    assert_eq!(repo.git(&["stash", "list"]).lines().count(), 1);
    session.close_and_wait().await;
}

/// Moving out of a stopped cherry-pick is one write: `--quit` puts the
/// operation down keeping every commit an earlier step made, the tree
/// goes into a stash, and the move lands. Nothing is undone — that is the
/// `--abort` still on the exit card (デザイン規約 §進行中の操作から出る).
#[tokio::test(flavor = "multi_thread")]
async fn a_move_out_of_a_stopped_pick_puts_it_in_a_stash() {
    let mut repo = colliding_branches();
    repo.commit_file("both.txt", "ours\n", "main");
    let before = repo.git(&["rev-parse", "HEAD"]);
    repo.git_expect_failure(&["cherry-pick", "other"]);
    assert!(
        repo.git(&["status", "--porcelain=v2"]).contains("u UU"),
        "the pick stopped on a conflict"
    );

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::CheckoutLeavingOperation {
            target: platitude_core::branch::CheckoutTarget::Branch {
                name: "other".into(),
            },
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Checkout).await, None);
    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "other");
    assert_eq!(
        repo.git(&["status", "--porcelain=v2"]),
        "",
        "the tree went into the stash, so nothing is in the move's way"
    );
    assert_eq!(
        repo.git(&["stash", "list"]).lines().count(),
        1,
        "and it is still somewhere: the entry is not popped at the far end"
    );
    assert_eq!(
        repo.git(&["rev-parse", "main"]),
        before,
        "the branch it was on is where it was — nothing was rewound"
    );
    assert!(
        !repo.path.join(".git/sequencer").exists(),
        "nothing of the pick is left for the next command to trip over"
    );
    session.close_and_wait().await;
}

/// The same move out of a stopped rebase aborts instead: `rebase --quit`
/// leaves HEAD detached on the half-rewritten line with every copy made so
/// far unreferenced, while `--abort` puts the branch back, and a replay is
/// not work in hand.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_out_of_a_stopped_rebase_puts_the_branch_back() {
    let mut repo = colliding_branches();
    repo.commit_file("both.txt", "ours\n", "mine");
    let before = repo.git(&["rev-parse", "HEAD"]);
    repo.git_expect_failure(&["rebase", "other"]);

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::CheckoutLeavingOperation {
            target: platitude_core::branch::CheckoutTarget::Branch {
                name: "other".into(),
            },
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Checkout).await, None);
    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "other");
    assert_eq!(
        repo.git(&["rev-parse", "main"]),
        before,
        "the branch the rebase was rewriting is back where it started"
    );
    assert_eq!(
        repo.git(&["stash", "list"]),
        "",
        "an abort leaves nothing to carry, so no entry is made"
    );
    session.close_and_wait().await;
}

/// With no operation standing (a reader ran `cherry-pick --quit`), the
/// unmerged index alone is in the way, and the same two steps clear it.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_out_of_unmerged_files_stashes_them_with_no_operation_to_put_down() {
    let mut repo = colliding_branches();
    repo.commit_file("both.txt", "ours\n", "main");
    repo.git_expect_failure(&["cherry-pick", "other"]);
    repo.git(&["cherry-pick", "--quit"]);
    assert!(
        repo.git(&["status", "--porcelain=v2"]).contains("u UU"),
        "the operation is gone and the conflict is not"
    );

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::CheckoutLeavingOperation {
            target: platitude_core::branch::CheckoutTarget::Branch {
                name: "other".into(),
            },
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Checkout).await, None);
    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "other");
    assert_eq!(repo.git(&["status", "--porcelain=v2"]), "");
    assert_eq!(repo.git(&["stash", "list"]).lines().count(), 1);
    session.close_and_wait().await;
}

/// With nothing standing and nothing colliding, git carries the work
/// across itself.
#[tokio::test(flavor = "multi_thread")]
async fn nothing_in_the_way_means_nothing_is_put_aside() {
    let mut repo = colliding_branches();
    // On neither branch, so nothing it could collide with.
    repo.write_file("spare.txt", "uncommitted\n");

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::CheckoutLeavingOperation {
            target: platitude_core::branch::CheckoutTarget::Branch {
                name: "other".into(),
            },
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Checkout).await, None);
    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "other");
    assert_eq!(
        repo.git(&["stash", "list"]),
        "",
        "nothing was in the way, so nothing was put aside"
    );
    assert_eq!(
        std::fs::read_to_string(repo.path.join("spare.txt")).unwrap(),
        "uncommitted\n",
        "and the work came with it"
    );
    session.close_and_wait().await;
}

/// Walking away from `Move <branch> to <remote branch>?` costs the cherry-pick nothing.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_that_has_to_ask_leaves_the_operation_standing() {
    let mut repo = colliding_branches();
    // `other` holds a commit `main` does not, so moving it onto `main`
    // would put that one out of reach: the case the question is for.
    repo.commit_file("both.txt", "ours\n", "main");
    repo.git_expect_failure(&["cherry-pick", "other"]);

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::CheckoutMovingBranch {
            local: "other".into(),
            start: "main".into(),
            leaving: true,
            agreed: None,
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Checkout).await, None);
    assert!(
        sink.count(|e| matches!(
            e,
            platitude_core::session::SessionEvent::MoveNeedsAsk { .. }
        )) > 0,
        "the move came back as a question"
    );
    assert!(
        repo.git(&["status", "--porcelain=v2"]).contains("u UU"),
        "and the pick it would have undone is still standing"
    );
    session.close_and_wait().await;
}

/// The question says how many commits the move takes off the branch — the
/// branch's own, whatever a tag of the same name points at.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_that_has_to_ask_counts_what_the_branch_loses() {
    let mut repo = colliding_branches();
    repo.git(&["switch", "other"]);
    repo.commit_file("more.txt", "more\n", "other again");
    repo.git(&["switch", "main"]);
    repo.git(&["tag", "other", "main"]);

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::CheckoutMovingBranch {
            local: "other".into(),
            start: "main".into(),
            leaving: false,
            agreed: None,
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Checkout).await, None);
    assert_eq!(
        sink.count(|e| matches!(
            e,
            platitude_core::session::SessionEvent::MoveNeedsAsk { lost: 2, .. }
        )),
        1,
        "the move came back as a question naming the two commits it would take off"
    );
    session.close_and_wait().await;
}

/// The last `Move <branch> to <remote branch>?` the session asked: how many commits, over which
/// two, and whether it asks to follow a start that moved on from where the
/// move landed.
fn last_asked(sink: &CaptureSink) -> (u32, platitude_core::session::MoveSeen, bool) {
    sink.events
        .lock()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match e {
            SessionEvent::MoveNeedsAsk {
                lost, seen, follow, ..
            } => Some((*lost, *seen, *follow)),
            _ => None,
        })
        .expect("asked")
}

/// A remote branch's local one made off a reading no remote owns lands at
/// the commit its row showed, the work carried across, and the session
/// says it tracks nothing — and whose the reading is, as the remotes read
/// then (`SessionEvent::NotTracking`). The write itself answers as landed:
/// git's refusal to track touched nothing the move did.
#[tokio::test(flavor = "multi_thread")]
async fn a_branch_made_off_a_reading_no_remote_owns_lands_and_says_it_tracks_nothing() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.commit_file("a.txt", "two\n", "second");
    repo.git(&["update-ref", "refs/remotes/gone/main", "HEAD~1"]);
    repo.write_file("mine.txt", "mine\n");
    let at = oid(&repo.git(&["rev-parse", "refs/remotes/gone/main"]));

    let (sink, session) = opened(&repo).await;
    let asked = session
        .submit(TreeWrite::Checkout {
            target: platitude_core::branch::CheckoutTarget::Create {
                local: "made".into(),
                at,
                reading: platitude_core::remote::TrackingRef::listed("gone/main"),
            },
        })
        .expect("accepted")
        .id;
    assert_eq!(write_answer(&sink, asked).await, None, "the move lands");

    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "made");
    assert_eq!(
        std::fs::read_to_string(repo.path.join("a.txt")).unwrap(),
        "one\n"
    );
    assert_eq!(
        std::fs::read_to_string(repo.path.join("mine.txt")).unwrap(),
        "mine\n",
        "the work came along"
    );
    let told = sink.events.lock().unwrap().iter().find_map(|e| match e {
        SessionEvent::NotTracking {
            local,
            reading,
            owning,
            ..
        } => Some((local.clone(), reading.short().to_string(), *owning)),
        _ => None,
    });
    assert_eq!(
        told,
        Some((
            "made".to_string(),
            "gone/main".to_string(),
            platitude_core::remote::Owning::Nobody
        ))
    );
    session.close_and_wait().await;
}

/// A new worktree's branch made off a reading two remotes fetch into
/// stands in the worktree at the commit its row showed, and the session
/// says it tracks nothing, naming the remotes — in the listing's order —
/// whose fetch settings collide (`SessionEvent::NotTracking`), as a move
/// made off one does.
#[tokio::test(flavor = "multi_thread")]
async fn a_worktree_made_off_a_reading_two_remotes_fetch_into_says_it_tracks_nothing() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.commit_file("a.txt", "two\n", "second");
    for remote in ["origin", "mirror"] {
        repo.git(&["config", &format!("remote.{remote}.url"), "../nowhere"]);
        repo.git(&[
            "config",
            &format!("remote.{remote}.fetch"),
            "+refs/heads/*:refs/remotes/origin/*",
        ]);
    }
    repo.git(&["update-ref", "refs/remotes/origin/x", "HEAD~1"]);
    let at = oid(&repo.git(&["rev-parse", "refs/remotes/origin/x"]));
    let path = repo.path.with_file_name("x-tree");

    let (sink, session) = opened(&repo).await;
    let asked = session
        .submit(TreeWrite::AddWorktree {
            path: path.to_string_lossy().into_owned(),
            on: platitude_core::worktrees::WorktreeOn::Tracking {
                local: "x".into(),
                at,
                reading: platitude_core::remote::TrackingRef::listed("origin/x"),
            },
            name: "x-tree".into(),
        })
        .expect("accepted")
        .id;
    assert_eq!(
        write_answer(&sink, asked).await,
        None,
        "the worktree stands"
    );

    assert_eq!(
        oid(&repo.git(&["rev-parse", "refs/heads/x"])),
        at,
        "the branch is made at the commit the row showed"
    );
    assert!(
        !repo.git_ok(&["config", "branch.x.remote"]),
        "git set no upstream"
    );
    let told = sink.events.lock().unwrap().iter().find_map(|e| match e {
        SessionEvent::NotTracking {
            local,
            reading,
            owning,
            fetchers,
        } => Some((
            local.clone(),
            reading.short().to_string(),
            *owning,
            fetchers.clone(),
        )),
        _ => None,
    });
    assert_eq!(
        told,
        Some((
            "x".to_string(),
            "origin/x".to_string(),
            platitude_core::remote::Owning::Shared,
            vec!["mirror".to_string(), "origin".to_string()]
        ))
    );
    session.close_and_wait().await;
}

/// What the session said a landed move wrote over: the branch and how many
/// commits (`SessionEvent::MoveRanOver`).
fn ran_over(sink: &CaptureSink) -> Option<(String, u32)> {
    sink.events.lock().unwrap().iter().find_map(|e| match e {
        SessionEvent::MoveRanOver { local, count } => Some((local.clone(), *count)),
        _ => None,
    })
}

/// `other` moved onto `main`, answering the question with `agreed`.
fn moving_other(agreed: Option<platitude_core::session::MoveSeen>) -> TreeWrite {
    TreeWrite::CheckoutMovingBranch {
        local: "other".into(),
        start: "main".into(),
        leaving: false,
        agreed,
    }
}

/// The `Move <branch> to <remote branch>?` answer carries the two commits it showed: the move
/// lands on the one it moves onto whatever the branch holds by then — here
/// amended while the question stood, the same count over another commit —
/// and says what it wrote over beyond what the question showed, asking
/// nothing again.
#[tokio::test(flavor = "multi_thread")]
async fn an_agreed_move_lands_where_it_was_shown_and_says_what_more_it_took() {
    let mut repo = colliding_branches();
    let (sink, session) = opened(&repo).await;
    let asked_first = session.submit(moving_other(None)).expect("accepted").id;
    assert_eq!(write_answer(&sink, asked_first).await, None);
    let (lost, seen, follow) = last_asked(&sink);
    assert_eq!((lost, follow), (1, false), "a first asking");
    repo.git(&["switch", "other"]);
    repo.git(&["commit", "--amend", "-m", "other, amended"]);
    repo.git(&["switch", "main"]);
    let answer = session
        .submit(moving_other(Some(seen)))
        .expect("accepted")
        .id;
    assert_eq!(write_answer(&sink, answer).await, None);
    assert_eq!(asked(&sink), 1, "nothing asked again");
    assert_eq!(
        standing(&mut repo),
        (seen.onto.to_hex(), "other".to_string()),
        "moved onto the commit the question showed and landed on"
    );
    assert_eq!(
        ran_over(&sink),
        Some(("other".to_string(), 1)),
        "the amended commit it wrote over is said"
    );
    session.close_and_wait().await;
}

/// Where the move goes moving while the question stood — a fetch, here a
/// commit on `main` — changes neither of the two commits the answer agreed
/// to: the move lands on the one the question showed, then asks whether to
/// follow the start, naming it.
#[tokio::test(flavor = "multi_thread")]
async fn a_start_moved_while_the_question_stood_is_landed_short_of_and_asked_to_follow() {
    let mut repo = colliding_branches();
    let (sink, session) = opened(&repo).await;
    let asked_first = session.submit(moving_other(None)).expect("accepted").id;
    assert_eq!(write_answer(&sink, asked_first).await, None);
    let (_, seen, _) = last_asked(&sink);
    let later = repo.commit_file_id("later.txt", "later\n", "main, later");
    let answer = session
        .submit(moving_other(Some(seen)))
        .expect("accepted")
        .id;
    assert_eq!(write_answer(&sink, answer).await, None);
    assert_eq!(
        standing(&mut repo),
        (seen.onto.to_hex(), "other".to_string()),
        "landed on the commit the question showed"
    );
    let (lost, now, follow) = last_asked(&sink);
    assert_eq!(
        (lost, now.tip, now.onto.to_hex(), follow),
        (0, seen.onto, later, true),
        "asked to follow the start where it stands now"
    );
    session.close_and_wait().await;
}

/// An agreed move goes on whatever the branch holds: a commit written to it
/// from outside between the weighing and the move — held at the weighing's
/// count, and written as another tool would — leaves the held move reading
/// the branch again (`build::move_held`), goes with the move, and is said
/// once it landed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_commit_written_from_outside_mid_move_goes_with_it_and_is_said() {
    let mut repo = colliding_branches();
    let (sink, session) = opened(&repo).await;
    let asked_first = session.submit(moving_other(None)).expect("accepted").id;
    assert_eq!(write_answer(&sink, asked_first).await, None);
    let (_, seen, _) = last_asked(&sink);
    let tip = seen.tip.to_hex();
    let weighed = move |event: &SessionEvent| {
        matches!(event, SessionEvent::CommandStarted { display, .. }
            if display.starts_with("git rev-list --count") && display.contains(&tip))
    };
    let from = sink.events.lock().unwrap().len();
    let release = sink.park_once("the weighing", weighed.clone());
    let moving = session
        .submit(moving_other(Some(seen)))
        .expect("accepted")
        .id;
    sink.wait_for("the move weighing the branch", |events| {
        events[from..].iter().any(&weighed).then_some(())
    })
    .await;
    let outside = repo.git(&[
        "commit-tree",
        "-p",
        "other",
        "-m",
        "outside",
        "other^{tree}",
    ]);
    repo.git(&["update-ref", "refs/heads/other", &outside]);
    release.send(()).expect("the move is released");

    assert_eq!(write_answer(&sink, moving).await, None);
    assert_eq!(asked(&sink), 1, "nothing asked again");
    assert_eq!(
        standing(&mut repo),
        (seen.onto.to_hex(), "other".to_string()),
        "moved onto the commit the question showed and landed on"
    );
    assert_eq!(
        ran_over(&sink),
        Some(("other".to_string(), 1)),
        "the commit made from outside is said"
    );
    session.close_and_wait().await;
}

/// The `Move <branch> to <remote branch>?` questions asked so far.
fn asked(sink: &CaptureSink) -> usize {
    sink.count(|e| matches!(e, SessionEvent::MoveNeedsAsk { .. }))
}

/// Where the branch and HEAD stand.
fn standing(repo: &mut TestRepo) -> (String, String) {
    (
        repo.git(&["rev-parse", "other"]),
        repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]),
    )
}

/// An answer to other commits than the move finds is no answer, but a move
/// that takes nothing needs none: the branch moved while the question stood,
/// onto where the move goes, is moved and landed on unasked, as a first press
/// is.
#[tokio::test(flavor = "multi_thread")]
async fn an_agreed_move_whose_branch_moved_to_take_nothing_goes_unasked() {
    let mut repo = colliding_branches();
    let (sink, session) = opened(&repo).await;
    let asked_first = session.submit(moving_other(None)).expect("accepted").id;
    assert_eq!(write_answer(&sink, asked_first).await, None);
    let (_, seen, _) = last_asked(&sink);
    repo.git(&["branch", "--force", "other", "main"]);
    let answer = session
        .submit(moving_other(Some(seen)))
        .expect("accepted")
        .id;
    assert_eq!(write_answer(&sink, answer).await, None);
    assert_eq!(asked(&sink), 1, "nothing asked again");
    assert_eq!(
        standing(&mut repo),
        (repo.git(&["rev-parse", "main"]), "other".to_string()),
        "moved and landed on"
    );
    assert_eq!(ran_over(&sink), None, "nothing written over");
    session.close_and_wait().await;
}

/// `other` a commit off `main`'s parent, `main` one past it: moving `other`
/// onto `main` takes one, and `other` moved back to the parent takes none.
fn diverged_by_one() -> (TestRepo, String, String) {
    let mut repo = colliding_branches();
    let root = repo.git(&["rev-parse", "main"]);
    let later = repo.commit_file_id("later.txt", "later\n", "main, later");
    (repo, root, later)
}

/// The weighing of the move from `tip` onto `onto` (`commit::count_beyond`).
fn weighing(onto: &str, tip: &str) -> impl Fn(&SessionEvent) -> bool + Send + Clone + 'static {
    let range = format!("{onto}..{tip}");
    move |event: &SessionEvent| {
        matches!(event, SessionEvent::CommandStarted { display, .. }
            if display.starts_with("git rev-list --count") && display.contains(&range))
    }
}

/// A held move the branch moved under reads it again and goes on: moved
/// from outside, between the weighing and the move, back to a commit `main`
/// holds, it loses nothing past what the move onto `main` keeps.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_branch_moved_under_the_move_to_take_nothing_is_moved_unasked() {
    let (mut repo, root, later) = diverged_by_one();
    let (sink, session) = opened(&repo).await;
    let asked_first = session.submit(moving_other(None)).expect("accepted").id;
    assert_eq!(write_answer(&sink, asked_first).await, None);
    let (_, seen, _) = last_asked(&sink);
    let weighed = weighing(&later, &seen.tip.to_hex());
    let from = sink.events.lock().unwrap().len();
    let release = sink.park_once("the weighing", weighed.clone());
    let moving = session
        .submit(moving_other(Some(seen)))
        .expect("accepted")
        .id;
    sink.wait_for("the move weighing the branch", |events| {
        events[from..].iter().any(&weighed).then_some(())
    })
    .await;
    repo.git(&["update-ref", "refs/heads/other", &root]);
    release.send(()).expect("the move is released");

    assert_eq!(write_answer(&sink, moving).await, None);
    assert_eq!(asked(&sink), 1, "nothing asked again");
    assert_eq!(
        standing(&mut repo),
        (later, "other".to_string()),
        "moved and landed on"
    );
    assert_eq!(
        ran_over(&sink),
        None,
        "nothing past what main holds written over"
    );
    session.close_and_wait().await;
}

/// …but a branch that keeps moving under the move is asked about at the
/// second time, whatever the move would take: the move is not taken again
/// for as long as something outside writes the branch.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_branch_moved_under_the_move_twice_is_asked_about() {
    let (mut repo, root, later) = diverged_by_one();
    let (sink, session) = opened(&repo).await;
    let asked_first = session.submit(moving_other(None)).expect("accepted").id;
    assert_eq!(write_answer(&sink, asked_first).await, None);
    let (_, seen, _) = last_asked(&sink);
    let first = weighing(&later, &seen.tip.to_hex());
    let second = weighing(&later, &root);
    let from = sink.events.lock().unwrap().len();
    let release = sink.park_once("the first weighing", first.clone());
    let moving = session
        .submit(moving_other(Some(seen)))
        .expect("accepted")
        .id;
    sink.wait_for("the move weighing the branch", |events| {
        events[from..].iter().any(&first).then_some(())
    })
    .await;
    repo.git(&["update-ref", "refs/heads/other", &root]);
    let release_again = sink.park_once("the second weighing", second.clone());
    release.send(()).expect("the move is released");
    sink.wait_for("the move weighing the branch again", |events| {
        events[from..].iter().any(&second).then_some(())
    })
    .await;
    repo.git(&["update-ref", "refs/heads/other", &later]);
    release_again.send(()).expect("the move is released again");

    assert_eq!(write_answer(&sink, moving).await, None);
    assert_eq!(standing(&mut repo).1, "main", "nothing moved");
    let (lost, now, follow) = last_asked(&sink);
    assert_eq!(
        (lost, now.tip.to_hex(), follow),
        (0, later, false),
        "asked at the third weighing, taking nothing"
    );
    session.close_and_wait().await;
}

/// The branch HEAD stands on moves holding to no tip: a commit made on it in
/// this worktree between the weighing and the switch goes with the move, and
/// is said once the move landed, the discard log told
/// (`SessionEvent::MoveRanOver`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_move_of_the_current_branch_that_wrote_over_a_commit_says_so() {
    let mut repo = colliding_branches();
    repo.git(&["switch", "other"]);
    let (sink, session) = opened(&repo).await;
    let asked_first = session.submit(moving_other(None)).expect("accepted").id;
    assert_eq!(write_answer(&sink, asked_first).await, None);
    let (_, seen, _) = last_asked(&sink);
    let weighed = weighing(&seen.onto.to_hex(), &seen.tip.to_hex());
    let from = sink.events.lock().unwrap().len();
    let release = sink.park_once("the weighing", weighed.clone());
    let moving = session
        .submit(moving_other(Some(seen)))
        .expect("accepted")
        .id;
    sink.wait_for("the move weighing the branch", |events| {
        events[from..].iter().any(&weighed).then_some(())
    })
    .await;
    repo.commit_file("outside.txt", "outside\n", "outside");
    release.send(()).expect("the move is released");

    assert_eq!(write_answer(&sink, moving).await, None);
    assert_eq!(
        standing(&mut repo),
        (seen.onto.to_hex(), "other".to_string()),
        "moved and landed on"
    );
    assert_eq!(
        ran_over(&sink),
        Some(("other".to_string(), 1)),
        "the commit it wrote over is said"
    );
    session.close_and_wait().await;
}

/// A branch on the commit it goes to already is landed on, and nothing is
/// written over: the newest line of its reflog is an earlier write's — an
/// amend, whose new commit was pushed since, or an earlier move that took a
/// commit — and what that one replaced is no news, on the branch HEAD stands
/// on and on another.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_onto_where_the_branch_stands_says_nothing_was_written_over() {
    for (moved_before, on_it) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut repo = colliding_branches();
        repo.git(&["switch", "other"]);
        if moved_before {
            repo.git(&["switch", "--no-track", "--force-create", "other", "main"]);
        } else {
            repo.git(&["commit", "--amend", "-m", "other, amended"]);
            repo.git(&["branch", "--force", "main", "other"]);
        }
        repo.git(&["switch", if on_it { "other" } else { "main" }]);
        let there = repo.git(&["rev-parse", "main"]);
        let (sink, session) = opened(&repo).await;

        let moving = session.submit(moving_other(None)).expect("accepted").id;

        let case = format!("moved before {moved_before}, HEAD on it {on_it}");
        assert_eq!(write_answer(&sink, moving).await, None, "{case}");
        assert_eq!(asked(&sink), 0, "{case}: nothing to ask");
        assert_eq!(
            standing(&mut repo),
            (there, "other".to_string()),
            "{case}: landed on"
        );
        assert_eq!(ran_over(&sink), None, "{case}: nothing written over");
        assert_eq!(
            sink.count(|e| matches!(e, SessionEvent::DiscardsChanged { .. })),
            0,
            "{case}: nothing for the discard log"
        );
        session.close_and_wait().await;
    }
}

/// A landing git refuses after the branch moved puts the branch back where it
/// stood: here the branch out in another worktree, which `switch` will not
/// take — the move answers git's refusal, the branch on its tip.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_landing_puts_the_branch_back() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "root");
    let tip = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["branch", "behind"]);
    repo.commit_file("a.txt", "2\n", "ahead");
    let holder = repo.path.with_file_name("holder");
    let holder_at = holder.to_string_lossy().into_owned();
    repo.git(&["worktree", "add", &holder_at, "behind"]);

    let (sink, session) = opened(&repo).await;
    let moving = session
        .submit(TreeWrite::CheckoutMovingBranch {
            local: "behind".into(),
            start: "main".into(),
            leaving: false,
            agreed: None,
        })
        .expect("accepted")
        .id;
    assert!(
        write_answer(&sink, moving).await.is_some(),
        "git's refusal of the landing is the answer"
    );
    assert_eq!(
        (
            repo.git(&["rev-parse", "behind"]),
            repo.git(&["rev-parse", "--abbrev-ref", "HEAD"])
        ),
        (tip, "main".to_string()),
        "the branch is back on its tip, HEAD where it was"
    );
    session.close_and_wait().await;
}

/// …but a landing git made and then failed on — its post-checkout hook's
/// status here — has HEAD on the branch already: the branch stays under it,
/// with the files and the index it landed with.
#[tokio::test(flavor = "multi_thread")]
async fn a_landing_git_made_and_failed_on_keeps_the_branch_under_head() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "root");
    repo.git(&["branch", "behind"]);
    let ahead = repo.commit_file_id("a.txt", "2\n", "ahead");
    repo.write_hook("post-checkout", "exit 1\n");

    let (sink, session) = opened(&repo).await;
    let moving = session
        .submit(TreeWrite::CheckoutMovingBranch {
            local: "behind".into(),
            start: "main".into(),
            leaving: false,
            agreed: None,
        })
        .expect("accepted")
        .id;
    assert!(
        write_answer(&sink, moving).await.is_some(),
        "the hook's status is the answer"
    );
    assert_eq!(
        (
            repo.git(&["rev-parse", "behind"]),
            repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]),
            repo.git(&["status", "--porcelain"])
        ),
        (ahead, "behind".to_string(), String::new()),
        "HEAD on the branch at the commit it landed on, nothing staged against it"
    );
    session.close_and_wait().await;
}

/// A branch that fell behind the start takes nothing off it: moved and
/// landed on, nothing asked.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_that_takes_nothing_off_the_branch_lands_on_it() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "root");
    repo.git(&["branch", "behind"]);
    let ahead = repo.commit_file_id("a.txt", "2\n", "ahead");

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::CheckoutMovingBranch {
            local: "behind".into(),
            start: "main".into(),
            leaving: false,
            agreed: None,
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Checkout).await, None);
    assert_eq!(
        sink.count(|e| matches!(e, SessionEvent::MoveNeedsAsk { .. })),
        0,
        "nothing to ask about"
    );
    assert_eq!(
        (
            repo.git(&["rev-parse", "behind"]),
            repo.git(&["rev-parse", "--abbrev-ref", "HEAD"])
        ),
        (ahead, "behind".to_string())
    );
    session.close_and_wait().await;
}

/// A carry whose session closes half-way finishes anyway, so the work it
/// emptied the tree of is put back — read from the repository, since
/// nobody is watching events (`operation::Lane::Local`).
///
/// Held at the stash: between it and the `switch` is the one stretch where
/// a stopped write would leave the work somewhere other than the tree.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_carry_whose_session_closes_half_way_still_puts_the_work_back() {
    let mut repo = TestRepo::init();
    repo.commit_file("both.txt", "l1\nl2\nl3\nl4\nl5\n", "root");
    repo.git(&["switch", "-c", "other"]);
    repo.commit_file("both.txt", "l1-THEIRS\nl2\nl3\nl4\nl5\n", "other");
    repo.git(&["switch", "main"]);
    repo.write_file("both.txt", "l1\nl2\nl3\nl4\nl5-MINE\n");

    let (sink, session) = opened(&repo).await;
    let release = sink.park_once("the carry", reached_the_stash);
    session
        .submit(TreeWrite::Checkout {
            target: platitude_core::branch::CheckoutTarget::Branch {
                name: "other".into(),
            },
        })
        .expect("accepted");
    sink.wait_for("the carry reaching its stash", |events| {
        events.iter().any(reached_the_stash).then_some(())
    })
    .await;
    session.close();
    release.send(()).expect("the carry is released");

    assert_eq!(write_result(&sink, OperationKind::Checkout).await, None);
    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "other");
    assert!(
        repo.git(&["stash", "list"]).is_empty(),
        "nothing was left in the stash for anybody to find later"
    );
    assert_eq!(
        std::fs::read_to_string(repo.path.join("both.txt")).unwrap(),
        "l1-THEIRS\nl2\nl3\nl4\nl5-MINE\n",
        "and the work is back in the tree the move landed in"
    );
    session.close_and_wait().await;
}

/// The stash a carry makes on its way round, as the sink announces it.
fn reached_the_stash(event: &SessionEvent) -> bool {
    matches!(event, SessionEvent::CommandStarted { display, .. }
        if display.starts_with("git stash push"))
}

/// A move that fails for a reason a stash cannot help with (a name git
/// rejects) stops there: nothing is stashed.
///
/// The one witness that the carry adds no write after such a failure
/// (`move_carrying`): the classifier's units
/// (`branch::tests::every_other_failure_stays_an_error`) stop at "other
/// words are not work in the way", so this stays pre-merge, not in
/// `periodic`.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_that_fails_outright_stashes_nothing() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "0\n", "root");
    repo.write_file("f.txt", "uncommitted\n");

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::Checkout {
            target: platitude_core::branch::CheckoutTarget::Branch {
                name: "no-such-branch".into(),
            },
        })
        .expect("accepted");
    assert!(
        write_result(&sink, OperationKind::Checkout).await.is_some(),
        "git rejected the branch name"
    );
    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "main");
    assert_eq!(
        std::fs::read_to_string(repo.path.join("f.txt")).unwrap(),
        "uncommitted\n",
        "the work never left the tree"
    );
    assert_eq!(repo.git(&["stash", "list"]), "", "no entry left behind");
    session.close_and_wait().await;
}

/// Left out of the pre-merge run: the refusal and the untouched pick are
/// git's, and the one reading of ours in it (this wording is not one a
/// stash gets past) is held by `branch::tests::every_other_failure_stays_an_error`.
mod periodic {
    use super::*;

    /// A plain `TreeWrite::Checkout` (not `CheckoutLeavingOperation`) is
    /// still git's refusal: core does not abort anything nobody asked it to.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "git's own refusal of a move while a pick stands: not worth the pre-merge run"]
    async fn an_ordinary_move_still_refuses_while_a_pick_is_standing() {
        let mut repo = colliding_branches();
        repo.commit_file("both.txt", "ours\n", "main");
        repo.git_expect_failure(&["cherry-pick", "other"]);

        let (sink, session) = opened(&repo).await;
        session
            .submit(TreeWrite::Checkout {
                target: platitude_core::branch::CheckoutTarget::Branch {
                    name: "other".into(),
                },
            })
            .expect("accepted");
        let error = write_result(&sink, OperationKind::Checkout).await;
        assert!(
            error.is_some_and(|e| e.contains("cherry-picking")),
            "git's own refusal comes through"
        );
        assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "main");
        assert!(
            repo.git(&["status", "--porcelain=v2"]).contains("u UU"),
            "the stopped pick is untouched"
        );
        session.close_and_wait().await;
    }
}
