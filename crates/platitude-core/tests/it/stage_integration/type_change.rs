//! A path's change of type (a symlink in the index, a regular file on
//! disk): git prints it as the path deleted and made again, a patch each,
//! and no part of one of them is a step of the change — git refuses it or
//! leaves the path half changed. The app's pane greys the parts' tools on
//! such a diff (`encode::rows::is_type_change`); these hold what git does
//! with a part, hunk 0 being the deletion and hunk 1 the making.

use crate::support::exec::env;
use crate::support::stage::{buckets, fp};
use crate::support::{TestRepo, info};
use platitude_core::details::DiffTarget;
use platitude_core::patch::HunkSelect;
use platitude_core::stage;

/// `x` a symlink to `other/place` in HEAD and the index, a three-line
/// regular file on disk. `core.symlinks` is said, so git reads the file's
/// type off the disk on every OS.
fn type_changed() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.git(&["config", "core.symlinks", "true"]);
    repo.commit_file("x", "other/place", "a file");
    let blob = repo.git(&["rev-parse", ":x"]);
    repo.git(&["update-index", "--cacheinfo", &format!("120000,{blob},x")]);
    repo.git(&["commit", "-q", "-m", "a link"]);
    repo.write_file("x", "one\ntwo\nthree\n");
    repo
}

fn target() -> DiffTarget {
    DiffTarget::Unstaged { path: "x".into() }
}

#[tokio::test]
async fn staging_the_made_side_alone_is_refused_as_already_in_the_index() {
    let mut repo = type_changed();
    let repo_info = info(&repo).await;
    let (exec, cancel) = env();
    let seen = fp(&repo_info, &target()).await;

    let err = stage::apply_partial(
        &exec,
        &repo_info,
        &target(),
        &[HunkSelect::whole(1)],
        seen,
        &cancel,
    )
    .await
    .expect_err("the link is still in the index");
    assert!(err.to_string().contains("already exists in index"), "{err}");
    assert_eq!(
        repo.git(&["ls-files", "-s", "--", "x"]).split(' ').next(),
        Some("120000")
    );
}

#[tokio::test]
async fn discarding_the_deleted_side_alone_is_refused_as_already_on_disk() {
    let repo = type_changed();
    let repo_info = info(&repo).await;
    let (exec, cancel) = env();
    let seen = fp(&repo_info, &target()).await;

    let err = stage::discard_partial(
        &exec,
        &repo_info,
        &target(),
        &[HunkSelect::whole(0)],
        seen,
        &cancel,
    )
    .await
    .expect_err("the file is in the way of the link");
    assert!(
        err.to_string()
            .contains("already exists in working directory"),
        "{err}"
    );
    assert_eq!(
        std::fs::read_to_string(repo.path.join("x")).expect("the file stays"),
        "one\ntwo\nthree\n"
    );
}

/// Staged, the deletion takes the path out of the index and leaves the
/// file beside it untracked — neither the old link nor the new file.
#[tokio::test]
async fn staging_the_deleted_side_alone_leaves_the_file_untracked() {
    let repo = type_changed();
    let repo_info = info(&repo).await;
    let (exec, cancel) = env();
    let seen = fp(&repo_info, &target()).await;

    stage::apply_partial(
        &exec,
        &repo_info,
        &target(),
        &[HunkSelect::whole(0)],
        seen,
        &cancel,
    )
    .await
    .expect("git takes the deletion");
    let (staged, _, untracked) = buckets(&repo).await;
    assert_eq!(staged, ["x"]);
    assert_eq!(untracked, ["x"]);
}

/// Discarded, the making deletes the file from the disk and leaves no link
/// in its place.
#[tokio::test]
async fn discarding_the_made_side_alone_deletes_the_file() {
    let repo = type_changed();
    let repo_info = info(&repo).await;
    let (exec, cancel) = env();
    let seen = fp(&repo_info, &target()).await;

    stage::discard_partial(
        &exec,
        &repo_info,
        &target(),
        &[HunkSelect::whole(1)],
        seen,
        &cancel,
    )
    .await
    .expect("git takes the making back");
    assert!(
        std::fs::symlink_metadata(repo.path.join("x")).is_err(),
        "nothing stands at x"
    );
}
