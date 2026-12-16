//! A merge or a rebase pressed on a ref's row takes that row's commit
//! (`integrate::Pressed`, `writes::history`). A rebase hands git the commit
//! by its id. A merge hands it the ref's name while the ref stands on the
//! row's commit — read as each attempt runs, a carried merge's retry too,
//! by the name git reads as that ref alone —, so the merge is titled and its
//! conflicts are labelled by the name; once the ref has left the row's
//! commit, or is not in this clone, the commit goes in by its id. Where the
//! ref stands elsewhere once it landed, the write is told after
//! (`SessionEvent::RowRefMoved`).

use std::sync::Arc;

use crate::support::session::{CaptureSink, opened};
use crate::support::{TestRepo, oid};
use platitude_core::integrate::{MergeOptions, Pressed, RebaseOptions};
use platitude_core::refs::RefNamespace;
use platitude_core::session::{HistoryWrite, SessionEvent};
use platitude_core::{Oid, OperationId};

/// `main` two commits on from `root`, uncommitted work on it; a branch
/// `release` on `root`, and `aside` — a commit off `root` that only a
/// remote's tag `release` would mark. Answers `aside`.
fn release_twice() -> (TestRepo, Oid) {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "root\n", "root");
    repo.git(&["branch", "release"]);
    let aside = off_root(&mut repo, "aside.txt");
    repo.commit_file("b.txt", "b\n", "main one");
    repo.commit_file("c.txt", "c\n", "main two");
    repo.write_file("a.txt", "uncommitted\n");
    (repo, aside)
}

/// A commit off `main`'s first commit adding `file`, which no ref keeps.
fn off_root(repo: &mut TestRepo, file: &str) -> Oid {
    let root = repo.git(&["rev-list", "--max-parents=0", "main"]);
    repo.git(&["switch", "-q", "-c", "off-root", &root]);
    let made = oid(&repo.commit_file_id(file, "aside\n", "aside"));
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["branch", "-q", "-D", "off-root"]);
    made
}

/// What a landing told of the row's ref ([`SessionEvent::RowRefMoved`]):
/// a rebase, the ref's kind and name, the row's commit.
type Told = Option<(bool, RefNamespace, String, Oid)>;

/// The merge (`rebase` false) or the rebase of `on`, and what it answered:
/// git's error, whether a report came with it, and what it told of the row.
async fn pressed(repo: &mut TestRepo, on: Pressed, rebase: bool) -> (Option<String>, bool, Told) {
    pressed_with(repo, on, rebase, |_| {}).await
}

/// [`pressed`], `arm` handed the session's sink before the write goes in.
async fn pressed_with(
    repo: &mut TestRepo,
    on: Pressed,
    rebase: bool,
    arm: impl FnOnce(&Arc<CaptureSink>),
) -> (Option<String>, bool, Told) {
    let head = repo.head_seen();
    let (sink, session) = opened(repo).await;
    arm(&sink);
    let from = sink.events.lock().unwrap().len();
    let write = if rebase {
        HistoryWrite::Rebase {
            onto: on,
            options: RebaseOptions::default(),
            head,
        }
    } else {
        HistoryWrite::Merge {
            on,
            options: MergeOptions::default(),
            head,
        }
    };
    let id = session
        .submit(write)
        .map(|asked| asked.id)
        .expect("the session is open");
    let (error, reported) = answered(&sink, id).await;
    session.close_and_wait().await;
    // Told ahead of the write's answer (`session::page_reads`).
    let told = sink.events.lock().unwrap()[from..]
        .iter()
        .find_map(|e| match e {
            SessionEvent::RowRefMoved {
                rebase,
                space,
                name,
                row,
            } => Some((*rebase, *space, name.clone(), *row)),
            _ => None,
        });
    (error, reported, told)
}

async fn answered(sink: &CaptureSink, id: OperationId) -> (Option<String>, bool) {
    sink.wait_for("the write's answer", |evs| {
        evs.iter().find_map(|e| match e {
            SessionEvent::WriteFinished {
                id: got,
                error,
                report,
                ..
            } if *got == id => Some((error.clone(), report.is_some())),
            _ => None,
        })
    })
    .await
}

/// Where the write landed: the commit a merge brought in (its second
/// parent), or the one a rebase of `main`'s two commits went onto.
fn landed_on(repo: &mut TestRepo, rebase: bool) -> Oid {
    oid(&repo.git(&["rev-parse", if rebase { "HEAD~2" } else { "HEAD^2" }]))
}

/// The subject of the commit HEAD is on.
fn subject(repo: &mut TestRepo) -> String {
    repo.git(&["log", "-1", "--format=%s"])
}

/// The tag `release` stands only on a remote, on `aside`; here `release` is
/// a branch on another commit. git would read the name as the branch —
/// and merge it, or rebase onto it. The row's commit is what lands, a
/// merge titled by the tag; nothing points elsewhere, so nothing is told.
#[tokio::test(flavor = "multi_thread")]
async fn a_tag_only_a_remote_has_lands_its_rows_commit_titled_by_the_tag() {
    for rebase in [false, true] {
        let (mut repo, aside) = release_twice();
        let on = Pressed {
            oid: aside,
            name: Some("refs/tags/release".into()),
        };

        let (error, reported, told) = pressed(&mut repo, on, rebase).await;

        assert_eq!(
            (error, reported, told),
            (None, false, None),
            "rebase {rebase}"
        );
        assert_eq!(landed_on(&mut repo, rebase), aside, "rebase {rebase}");
        if !rebase {
            assert_eq!(subject(&mut repo), "Merge tag 'release'");
        }
        let carried = std::fs::read_to_string(repo.path.join("a.txt")).expect("a.txt");
        assert_eq!(carried, "uncommitted\n", "rebase {rebase}");
    }
}

/// A remote's tag `release` drawn on `aside`, and a tag `release` here on
/// the branch's commit, as a fetch that clobbers no tag leaves them: the
/// row's commit lands, titled by the name git gives the tag alone beside
/// the branch (`tags/release`), and nothing is told — a tag here on another
/// commit than a remote's row is no sign it moved.
#[tokio::test(flavor = "multi_thread")]
async fn a_remote_tags_row_beside_a_tag_here_elsewhere_tells_nothing() {
    for rebase in [false, true] {
        let (mut repo, aside) = release_twice();
        repo.git(&["tag", "release", "refs/heads/release"]);
        let on = Pressed {
            oid: aside,
            name: Some("refs/tags/release".into()),
        };

        let (error, reported, told) = pressed(&mut repo, on, rebase).await;

        assert_eq!(
            (error, reported, told),
            (None, false, None),
            "rebase {rebase}"
        );
        assert_eq!(landed_on(&mut repo, rebase), aside, "rebase {rebase}");
        if !rebase {
            assert_eq!(subject(&mut repo), "Merge tag 'tags/release'");
        }
    }
}

/// The branch's row pressed on its commit, and the branch moved before the
/// write's turn: the row's commit lands — handed to git by itself, the
/// name reading as the new one now, a merge titled by the branch all the
/// same — and that the branch points elsewhere is told.
#[tokio::test(flavor = "multi_thread")]
async fn a_branch_moved_after_the_press_lands_its_rows_commit_and_is_told_after() {
    for rebase in [false, true] {
        let (mut repo, aside) = release_twice();
        repo.git(&["branch", "-q", "-f", "release", &aside.to_hex()]);
        let on = crate::support::integrate::branch_row(&mut repo, "release");
        let moved_to = off_root(&mut repo, "later.txt");
        repo.git(&["branch", "-q", "-f", "release", &moved_to.to_hex()]);

        let (error, reported, told) = pressed(&mut repo, on, rebase).await;

        assert_eq!((error, reported), (None, false), "rebase {rebase}");
        assert_eq!(landed_on(&mut repo, rebase), aside, "rebase {rebase}");
        let branch = RefNamespace::LocalBranch;
        let owed = (rebase, branch, "release".to_string(), aside);
        assert_eq!(told, Some(owed), "rebase {rebase}");
        if !rebase {
            assert_eq!(subject(&mut repo), "Merge branch 'release'");
        }
    }
}

/// A moved branch's row merged by its commit into a branch other than the
/// default, `merge.log` on, the commit by another hand: the message is the
/// one `git merge` writes for the branch by name — `into <branch>`, the log
/// titled by the branch, no credit lines —, word for word, on every git
/// (`integrate::merge`'s `message_naming`).
#[tokio::test(flavor = "multi_thread")]
async fn a_moved_branch_merged_by_its_commit_is_titled_as_git_titles_the_branch() {
    let (mut repo, _) = release_twice();
    repo.git(&["restore", "--", "a.txt"]);
    // Made first: it comes back to `main`.
    let moved_to = off_root(&mut repo, "later.txt");
    let root = repo.git(&["rev-list", "--max-parents=0", "main"]);
    repo.git(&["switch", "-q", "-c", "theirs", &root]);
    repo.write_file("theirs.txt", "theirs\n");
    repo.git(&["add", "theirs.txt"]);
    repo.git(&[
        "commit",
        "-q",
        "--author=Other <other@example.com>",
        "-m",
        "by another hand",
    ]);
    let theirs = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["branch", "-q", "-D", "theirs"]);
    repo.git(&["switch", "-q", "-c", "topic"]);
    repo.git(&["config", "merge.log", "true"]);
    repo.git(&["branch", "-q", "-f", "release", &theirs]);
    let on = crate::support::integrate::branch_row(&mut repo, "release");
    repo.git(&["branch", "-q", "-f", "release", &moved_to.to_hex()]);
    let before = repo.git(&["rev-parse", "HEAD"]);

    let (error, _, _) = pressed(&mut repo, on, false).await;
    assert_eq!(error, None);
    let ours = repo.git(&["log", "-1", "--format=%B"]);
    repo.git(&["reset", "-q", "--hard", &before]);
    repo.git(&["branch", "-q", "-f", "release", &theirs]);
    repo.git(&["merge", "-q", "--no-edit", "release"]);
    let gits = repo.git(&["log", "-1", "--format=%B"]);

    assert_eq!(ours, gits);
    assert!(
        ours.starts_with("Merge branch 'release' into topic"),
        "{ours}"
    );
}

/// A branch's row merged over work in its way: git turns the merge down,
/// the work goes round through a stash and the merge runs again — by then a
/// tag `release` stands on another commit, made by another git while the
/// stash is pushed. The retry merges the branch's commit as the first try
/// would have, by the name git reads as the branch alone by then
/// (`heads/release`), and tells nothing: the branch never moved.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_tag_made_beside_the_branch_before_the_carried_retry_is_not_what_it_merges() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n2\n3\n", "root");
    let aside = off_root(&mut repo, "aside.txt");
    repo.git(&["switch", "-q", "-c", "release"]);
    let branch_tip = repo.commit_file_id("a.txt", "one\n2\n3\n", "on release");
    repo.git(&["switch", "-q", "main"]);
    repo.commit_file("b.txt", "b\n", "main one");
    repo.write_file("a.txt", "1\n2\nthree\n");
    let on = crate::support::integrate::branch_row(&mut repo, "release");
    let dir = repo.path.clone();

    let (error, reported, told) = pressed_with(&mut repo, on, false, move |sink| {
        sink.hook_once(
            |e| matches!(e, SessionEvent::CommandStarted { display, .. } if display.contains("stash push")),
            move || {
                crate::support::exec::beside(&dir, &["tag", "release", &aside.to_hex()]);
            },
        );
    })
    .await;

    assert_eq!((error, reported, told), (None, false, None));
    assert_eq!(oid(&repo.git(&["rev-parse", "refs/tags/release"])), aside);
    assert_eq!(repo.git(&["rev-parse", "HEAD^2"]), branch_tip);
    assert_eq!(subject(&mut repo), "Merge branch 'heads/release'");
    let carried = std::fs::read_to_string(repo.path.join("a.txt")).expect("a.txt");
    assert_eq!(
        carried, "one\n2\nthree\n",
        "the work went round and came back"
    );
}

/// A branch's row merged into work it conflicts with. Standing where it was
/// drawn, git is handed its name and labels the conflict by it, as a merge
/// typed by name is labelled. Moved since the press, the row's commit goes
/// in by its id — no name holds it — and the label git writes is that id
/// (measured on 2.55; `GITHEAD_<id>` is git's own to set and changes
/// nothing); the stopped merge is titled by the branch all the same, and
/// that the branch points elsewhere is told.
#[tokio::test(flavor = "multi_thread")]
async fn a_conflicted_merge_is_labelled_by_the_rows_name_while_the_ref_stands_there() {
    for moved in [false, true] {
        let mut repo = crate::support::integrate::conflicting_branches();
        let on = crate::support::integrate::branch_row(&mut repo, "side");
        let shown = on.oid;
        if moved {
            repo.git(&["switch", "-q", "side"]);
            repo.commit_file("later.txt", "l\n", "since the press");
            repo.git(&["switch", "-q", "main"]);
        }

        let (error, reported, told) = pressed(&mut repo, on, false).await;

        assert_eq!((error, reported), (None, false), "moved {moved}");
        assert_eq!(oid(&repo.git(&["rev-parse", "MERGE_HEAD"])), shown);
        let conflicted = std::fs::read_to_string(repo.path.join("f.txt")).expect("f.txt");
        let label = if moved {
            format!(">>>>>>> {}\n", shown.to_hex())
        } else {
            ">>>>>>> side\n".to_string()
        };
        assert!(conflicted.ends_with(&label), "moved {moved}: {conflicted}");
        let title = std::fs::read_to_string(repo.path.join(".git/MERGE_MSG")).expect("MERGE_MSG");
        assert!(
            title.starts_with("Merge branch 'side'\n"),
            "moved {moved}: {title}"
        );
        let owed = moved.then(|| (false, RefNamespace::LocalBranch, "side".to_string(), shown));
        assert_eq!(told, owed, "moved {moved}");
    }
}

/// An annotated tag's row standing where it was drawn merges as `git merge`
/// merges the tag by name, word for word, on every git: the tag's own
/// message in the merge commit's body where the histories went apart, and a
/// fast-forward onto its commit where HEAD is behind it (builtin/merge.c
/// `merging_a_throwaway_tag`: a tag that `refs/tags/<its name>` holds).
#[tokio::test(flavor = "multi_thread")]
async fn an_annotated_tags_row_merges_as_git_merges_the_tag_by_name() {
    for behind in [false, true] {
        let mut repo = TestRepo::init();
        repo.commit_file("a.txt", "root\n", "root");
        repo.git(&["switch", "-q", "-c", "rel"]);
        repo.commit_file("r.txt", "r\n", "on rel");
        repo.git(&["tag", "-a", "v1", "-m", "the v1 tag"]);
        repo.git(&["switch", "-q", "main"]);
        repo.git(&["branch", "-q", "-D", "rel"]);
        if !behind {
            repo.commit_file("m.txt", "m\n", "on main");
        }
        let before = repo.git(&["rev-parse", "HEAD"]);
        let on = Pressed {
            oid: oid(&repo.git(&["rev-parse", "v1^{commit}"])),
            name: Some("refs/tags/v1".into()),
        };

        let (error, reported, told) = pressed(&mut repo, on, false).await;
        assert_eq!(
            (error, reported, told),
            (None, false, None),
            "behind {behind}"
        );
        let ours = repo.git(&["log", "-1", "--format=%P%n%B"]);
        repo.git(&["reset", "-q", "--hard", &before]);
        repo.git(&["merge", "-q", "--no-edit", "v1"]);
        let gits = repo.git(&["log", "-1", "--format=%P%n%B"]);

        assert_eq!(ours, gits, "behind {behind}");
        let parents = ours.lines().next().unwrap_or_default().split(' ').count();
        assert_eq!(
            parents,
            if behind { 1 } else { 2 },
            "behind {behind}: {ours}"
        );
    }
}

/// What git itself does with the short names the rows draw — left to the
/// full gate (rules-refs/core.md `periodic`).
mod periodic {
    use super::*;

    /// Why a tag's row is not handed to git by its short name: with no tag
    /// of that name here, git merges the branch the name reads as.
    #[test]
    #[ignore = "what git's merge reads a short name as: not worth the pre-merge run"]
    fn git_merges_the_branch_a_tag_only_a_remote_has_is_named_after() {
        let (mut repo, _) = release_twice();
        repo.git(&["restore", "--", "a.txt"]);
        repo.git(&["switch", "-q", "release"]);
        let branch = repo.commit_file_id("r.txt", "r\n", "on release");
        repo.git(&["switch", "-q", "main"]);

        repo.git(&["merge", "--no-edit", "release"]);

        assert_eq!(repo.git(&["rev-parse", "HEAD^2"]), branch);
    }

    /// Why a branch's row is not handed to git by its short name: a tag of
    /// the same name is the one git reads.
    #[test]
    #[ignore = "what git's merge reads a short name as: not worth the pre-merge run"]
    fn git_reads_a_name_a_branch_and_a_tag_share_as_the_tag() {
        let (mut repo, aside) = release_twice();
        repo.git(&["restore", "--", "a.txt"]);
        repo.git(&["tag", "release", &aside.to_hex()]);

        repo.git(&["merge", "--no-edit", "release"]);

        assert_eq!(oid(&repo.git(&["rev-parse", "HEAD^2"])), aside);
    }
}

/// The moved branch's row with a tag `release` beside it: the row's commit
/// is merged by itself and titled by the name git gives the branch alone
/// (`heads/release`), as the merge by name where it stood is.
#[tokio::test(flavor = "multi_thread")]
async fn a_moved_branch_sharing_its_name_with_a_tag_is_titled_as_where_it_stood() {
    let (mut repo, aside) = release_twice();
    repo.git(&["branch", "-q", "-f", "release", &aside.to_hex()]);
    let on = crate::support::integrate::branch_row(&mut repo, "release");
    let moved_to = off_root(&mut repo, "later.txt");
    repo.git(&["branch", "-q", "-f", "release", &moved_to.to_hex()]);
    let root = repo.git(&["rev-list", "--max-parents=0", "main"]);
    repo.git(&["tag", "release", &root]);

    let (error, reported, _) = pressed(&mut repo, on, false).await;

    assert_eq!((error, reported), (None, false));
    assert_eq!(landed_on(&mut repo, false), aside);
    assert_eq!(subject(&mut repo), "Merge branch 'heads/release'");
}

/// A branch and a tag both `release`, on other commits: git reads the short
/// name as the tag. The branch's row merges the branch, by the name git
/// gives it alone (`heads/release`), and rebases onto it; it stands where
/// the row saw it, so nothing is told.
#[tokio::test(flavor = "multi_thread")]
async fn a_branch_sharing_its_name_with_a_tag_is_the_one_merged() {
    for rebase in [false, true] {
        let (mut repo, aside) = release_twice();
        repo.git(&["restore", "--", "a.txt"]);
        repo.git(&["switch", "-q", "release"]);
        repo.commit_file("r.txt", "r\n", "on release");
        repo.git(&["switch", "-q", "main"]);
        repo.git(&["tag", "release", &aside.to_hex()]);
        let tag_read = repo.git(&["rev-parse", "release"]);
        assert_eq!(oid(&tag_read), aside, "git reads `release` as the tag");
        let on = crate::support::integrate::branch_row(&mut repo, "release");
        let branch_tip = on.oid.to_hex();

        let (error, reported, told) = pressed(&mut repo, on, rebase).await;

        assert_eq!(
            (error, reported, told),
            (None, false, None),
            "rebase {rebase}"
        );
        if rebase {
            assert_eq!(
                repo.git(&["merge-base", "HEAD", "refs/heads/release"]),
                branch_tip,
                "main stands on the branch"
            );
        } else {
            assert_eq!(repo.git(&["rev-parse", "HEAD^2"]), branch_tip);
            assert_eq!(
                repo.git(&["log", "-1", "--format=%s"]),
                "Merge branch 'heads/release'"
            );
        }
    }
}

/// A branch standing on a merge commit made on `main`'s tip — a pull
/// request merged elsewhere — fast-forwards `main` onto it, and nothing is
/// told: the merge took the row's commit, whatever its parents read as.
#[tokio::test(flavor = "multi_thread")]
async fn a_fast_forward_onto_a_merge_commit_tells_nothing() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "root\n", "root");
    repo.git(&["switch", "-q", "-c", "feature"]);
    repo.commit_file("f.txt", "f\n", "on feature");
    repo.git(&["switch", "-q", "-c", "upstream", "main"]);
    repo.git(&["merge", "-q", "--no-ff", "--no-edit", "feature"]);
    repo.git(&["switch", "-q", "main"]);
    let on = crate::support::integrate::branch_row(&mut repo, "upstream");
    let merged = on.oid.to_hex();

    let (error, reported, told) = pressed(&mut repo, on, false).await;

    assert_eq!((error, reported, told), (None, false, None));
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), merged, "a fast-forward");
}
