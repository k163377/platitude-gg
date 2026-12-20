//! An opening held to the repository its folder is known for a worktree of
//! (`session::OpenAt::home`): a tab put back in, or come back to, a linked
//! worktree whose folder is something else by now.

use std::path::{Path, PathBuf};

use platitude_core::GitError;
use platitude_core::session::{OpenAt, RepoSession, RuleBook, SessionEvent};

use crate::support::session::{CaptureSink, TestSession};
use crate::support::{TestRepo, exec};

/// How the opening at `path`, held to the repository at `home`, came out: the
/// working tree it opened on, or the error.
async fn opening(path: &Path, home: &Path) -> Result<PathBuf, String> {
    let sink = CaptureSink::new();
    let session = TestSession::new(RepoSession::open(
        exec::isolated(),
        tokio::runtime::Handle::current(),
        OpenAt {
            path: path.to_path_buf(),
            home: Some(home.to_path_buf()),
        },
        sink.clone(),
        None,
        RuleBook::default(),
    ));
    let came = sink
        .wait_for("the opening's answer", |events| {
            events.iter().find_map(|event| match event {
                SessionEvent::Opened { info } => Some(Ok(info.workdir.clone())),
                SessionEvent::OpenFailed { path, error } => Some(Err(match error {
                    GitError::NotAWorktree { path: named } if named == path => "no worktree",
                    _ => "another failure",
                }
                .to_string())),
                _ => None,
            })
        })
        .await;
    session.close_and_wait().await;
    came
}

/// A linked worktree of `repo` beside it, by the folder `name`.
fn linked(repo: &mut TestRepo, name: &str) -> PathBuf {
    let path = repo.path.with_file_name(name);
    repo.git(&["worktree", "add", "--detach", &path.to_string_lossy()]);
    path
}

fn one_commit() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "c1");
    repo
}

fn refused() -> Result<PathBuf, String> {
    Err("no worktree".into())
}

/// Opened, either would show another repository, or the repository's own
/// worktree, as the worktree the tab names.
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_is_no_worktree_of_the_repository_any_more_is_not_opened() {
    let mut repo = one_commit();
    let home = repo.path.clone();
    let turned = linked(&mut repo, "turned");
    std::fs::remove_dir_all(&turned).expect("the worktree's folder is cleared");
    repo.git(&["init", "-q", &turned.to_string_lossy()]);
    assert_eq!(
        opening(&turned, &home).await,
        refused(),
        "another repository"
    );

    let inside = repo.path.join("inside");
    repo.git(&["worktree", "add", "--detach", &inside.to_string_lossy()]);
    std::fs::remove_file(inside.join(".git")).expect("its .git goes");
    assert_eq!(opening(&inside, &home).await, refused(), "git climbed out");
}

/// A worktree is held to its repository wherever git keeps that one: a bare
/// one is listed by its own folder.
#[tokio::test(flavor = "multi_thread")]
async fn a_worktree_of_the_repository_opens() {
    let mut repo = one_commit();
    let home = repo.path.clone();
    let topic = linked(&mut repo, "topic");
    assert!(opening(&topic, &home).await.is_ok(), "a linked one");
    assert!(opening(&home, &home).await.is_ok(), "its own");

    let bare = repo.path.with_file_name("bare.git");
    repo.git(&["clone", "-q", "--bare", ".", &bare.to_string_lossy()]);
    let of_bare = repo.path.with_file_name("of-bare");
    repo.git(&[
        "-C",
        &bare.to_string_lossy(),
        "worktree",
        "add",
        "--detach",
        &of_bare.to_string_lossy(),
    ]);
    assert!(opening(&of_bare, &bare).await.is_ok(), "a bare one's");
    assert_eq!(opening(&of_bare, &home).await, refused());
}

/// With the repository moved away and its worktrees repaired to it, the place
/// the tab knew it by holds nothing to hold the worktree to — and nothing to
/// fall back on.
#[tokio::test(flavor = "multi_thread")]
async fn a_worktree_whose_repository_moved_opens() {
    let mut repo = one_commit();
    let topic = linked(&mut repo, "topic");
    let moved = repo.path.with_file_name("moved");
    let home = repo.path.clone();
    std::fs::rename(&home, &moved).expect("the repository moves");
    repo.git_in(&moved, &["worktree", "repair"]);
    assert!(opening(&topic, &home).await.is_ok(), "its folder is gone");
    std::fs::create_dir(&home).expect("an empty folder is left there");
    assert!(opening(&topic, &home).await.is_ok(), "no repository in it");
}
