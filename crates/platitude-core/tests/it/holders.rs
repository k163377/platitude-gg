//! The probe a refused write's failure names its holder with
//! (`support::holders`), held to the shape the refusal takes on Windows: a
//! handle without delete sharing on the file git renames over or unlinks.

#![cfg(windows)]
// Test scaffolding may panic; `allow-*-in-tests` only covers `#[test]` fns.
#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use crate::support::TestRepo;
use crate::support::holders;
use crate::support::session::{opened, write_settled};
use platitude_core::session::TreeWrite;

/// `FILE_SHARE_READ | FILE_SHARE_WRITE`: everything but delete sharing,
/// the handle git and `std::fs` never open.
const NO_DELETE_SHARING: u32 = 0x1 | 0x2;

fn held(path: &Path) -> File {
    OpenOptions::new()
        .read(true)
        .share_mode(NO_DELETE_SHARING)
        .open(path)
        .expect("the file opened")
}

/// Whether `named` lists this process.
fn names_this_process(named: &str) -> bool {
    let me = format!("{} ", std::process::id());
    named.split(", ").any(|holder| holder.starts_with(&me))
}

/// The holders of a line `holders::of_refusal` said.
fn holders_in(named: &str) -> &str {
    named.rsplit_once(" by ").map_or("", |(_, list)| list)
}

/// Runs git with `args` in `dir`, where a file it writes is held without
/// delete sharing, and answers whether git went on regardless and the line
/// the probe says of what it refused, which must name this process.
fn refusal_named(repo: &mut TestRepo, dir: &Path, args: &[&str]) -> (bool, String) {
    let out = repo.git_attempt(dir, args);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let named = holders::of_refusal(dir, &stderr)
        .unwrap_or_else(|| panic!("git {args:?}: a refusal the probe reads: {stderr}"));
    assert!(names_this_process(holders_in(&named)), "{named}");
    (out.status.success(), named)
}

/// [`refusal_named`] for the index, whose refusal fails the git.
fn index_refusal_named(repo: &mut TestRepo, dir: &Path, args: &[&str]) {
    let (went_on, named) = refusal_named(repo, dir, args);
    assert!(
        !went_on,
        "git {args:?}: a refused index fails the git: {named}"
    );
}

#[test]
fn a_file_held_without_delete_sharing_is_named_with_its_holder() {
    let repo = TestRepo::init();
    let path = repo.path.join("held.txt");
    std::fs::write(&path, "held\n").expect("written");
    let _held = held(&path);
    let named = holders::holders(&path);
    assert!(names_this_process(&named), "this process holds it: {named}");
}

/// The flake's own shape, met by a test's own git: git renames
/// `index.lock` over `index`, the handle on `index` refuses it, and the
/// test's failure names who held the index.
#[test]
fn a_test_git_refused_names_the_holder_in_its_failure() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "a\n", "add a");
    repo.write_file("a.txt", "b\n");
    let _held = held(&repo.path.join(".git").join("index"));
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        repo.git(&["add", "--", "a.txt"]);
    }));
    let payload = failed.expect_err("an index held without delete sharing refuses the write");
    let said = payload
        .downcast_ref::<String>()
        .cloned()
        .unwrap_or_default();
    let named = said
        .lines()
        .find(|line| line.starts_with("held open now: "))
        .unwrap_or_else(|| panic!("the failure names the holder: {said}"));
    assert!(names_this_process(holders_in(named)), "{said}");
}

/// git words the refusal many ways — `reset`'s, `rm`'s, and `commit`'s
/// broken over two lines — and each is read.
#[test]
fn a_refusal_in_any_of_gits_words_names_who_holds_the_index() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "a\n", "add a");
    repo.write_file("a.txt", "b\n");
    repo.git(&["add", "--", "a.txt"]);
    let dir = repo.path.clone();
    let index = dir.join(".git").join("index");
    for args in [
        &["reset", "-q"][..],
        &["rm", "-q", "--cached", "--", "a.txt"],
        &["commit", "-q", "-m", "b"],
    ] {
        let held = held(&index);
        index_refusal_named(&mut repo, &dir, args);
        drop(held);
    }
}

/// A git run below the top prints and writes what it does from the top.
#[test]
fn a_refusal_in_a_subdirectory_names_who_holds_the_index() {
    let mut repo = TestRepo::init();
    repo.commit_file("sub/a.txt", "a\n", "add a");
    repo.write_file("sub/a.txt", "b\n");
    let _held = held(&repo.path.join(".git").join("index"));
    let sub = repo.path.join("sub");
    index_refusal_named(&mut repo, &sub, &["add", "--", "a.txt"]);
}

/// A linked worktree's index is in the git directory its `.git` file names.
#[test]
fn a_refusal_in_a_linked_worktree_names_who_holds_its_index() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "a\n", "add a");
    let side = repo.path.with_file_name("side");
    repo.git(&["worktree", "add", "-b", "side", &side.to_string_lossy()]);
    let git_dir = repo.git_in(&side, &["rev-parse", "--absolute-git-dir"]);
    std::fs::write(side.join("a.txt"), "b\n").expect("written");
    let _held = held(&Path::new(&git_dir).join("index"));
    index_refusal_named(&mut repo, &side, &["add", "--", "a.txt"]);
}

/// A checkout unlinks the file it replaces, and the handle on it refuses
/// that too — said, and gone on from: the switch exits 0 with the old file
/// left in the tree, which is why the probe reads every end.
#[test]
fn a_refused_unlink_names_who_holds_the_file() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "a\n", "add a");
    repo.git(&["switch", "-q", "-c", "other"]);
    repo.commit_file("a.txt", "other\n", "change a");
    repo.git(&["switch", "-q", "main"]);
    let file = repo.path.join("a.txt");
    let held = held(&file);
    let dir = repo.path.clone();
    let (went_on, named) = refusal_named(&mut repo, &dir, &["switch", "-q", "other"]);
    drop(held);
    assert!(
        named.starts_with(&format!("held open now: {} by ", file.display())),
        "{named}"
    );
    assert!(went_on, "git goes on past a refused unlink: {named}");
    assert_eq!(
        std::fs::read_to_string(&file).expect("read"),
        "a\n",
        "the old file stays"
    );
}

/// The same refusal met by a write the session makes: the sink names who
/// held the index as the write's git ends.
#[tokio::test(flavor = "multi_thread")]
async fn a_session_write_refused_names_who_holds_the_index() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "a\n", "add a");
    repo.write_file("a.txt", "b\n");
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    let held = held(&repo.path.join(".git").join("index"));
    let id = session
        .submit(TreeWrite::StagePaths {
            paths: vec!["a.txt".to_string()],
        })
        .map(|asked| asked.id)
        .expect("the stage was accepted");
    write_settled(&sink, id).await;
    drop(held);
    let refusals = sink.refusals();
    assert!(
        refusals
            .iter()
            .any(|named| names_this_process(holders_in(named))),
        "{refusals:#?}"
    );
    session.close_and_wait().await;
}
