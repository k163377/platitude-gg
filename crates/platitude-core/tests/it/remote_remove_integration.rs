//! A remote removed (`remote::remove`, `RemoteWrite::RemoveRemote`): what
//! git takes with it, the origin mark's half it leaves and this repository
//! takes off, and what stays behind naming a remote that is gone — and the
//! discard record of it (`discards::removed_remote`): what it keeps, and
//! what a restore puts back.

// Test scaffolding may panic; `allow-*-in-tests` only covers `#[test]` fns.
#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use crate::support::TestRepo;
use crate::support::exec::{env, isolated_global};
use crate::support::remote::origin_and_clone;
use crate::support::session::{opened, write_answer, write_settled};
use platitude_core::discards::{self, Discard, DiscardKind, RemovedRemote, Restore};
use platitude_core::remote;
use platitude_core::session::{ElsewhereWrite, RemoteWrite, Removed};
use tokio_util::sync::CancellationToken;

/// `origin` and `fork`, both pushed to: `main` tracks `origin/main` and
/// pushes to `fork`, `feat` tracks `fork/feat`, and `fork/side` holds a
/// commit nothing here has. `fork` is marked origin (both keys). Returns
/// what keeps the two remotes on disk, and that commit.
fn two_remotes() -> (TestRepo, TestRepo, TestRepo, String) {
    let (origin, mut work) = origin_and_clone();
    let (fork, _seed) = origin_and_clone();
    work.git(&["remote", "add", "fork", &fork.file_url()]);
    work.git(&["branch", "--set-upstream-to=origin/main", "main"]);
    work.git(&["switch", "-c", "feat"]);
    work.commit_file("feat.txt", "feat\n", "feat");
    work.git(&["push", "-u", "fork", "feat"]);
    work.git(&["switch", "-c", "side"]);
    let only_there = work.commit_file_id("side.txt", "side\n", "only on fork");
    work.git(&["push", "fork", "side"]);
    work.git(&["switch", "main"]);
    work.git(&["branch", "-D", "side"]);
    work.git(&["config", "branch.main.pushRemote", "fork"]);
    work.git(&["config", "remote.pushDefault", "fork"]);
    work.git(&["config", "checkout.defaultRemote", "fork"]);
    work.git(&["config", "remote.fork.tagOpt", "--no-tags"]);
    work.git(&["remote", "set-head", "fork", "feat"]);
    (origin, fork, work, only_there)
}

async fn remove(work: &TestRepo, name: &str) -> Result<(), platitude_core::GitError> {
    let (exec, cancel) = env();
    remote::remove(&exec, &work.path, name, &cancel).await
}

/// The same, by a git that reads `work`'s own global file — the one
/// `git config --global` wrote there; the suite's executor reads none.
async fn remove_beside_global(work: &TestRepo, name: &str) -> Result<(), platitude_core::GitError> {
    let exec = isolated_global(work.global_config());
    remote::remove(&exec, &work.path, name, &CancellationToken::new()).await
}

fn local_keys(work: &mut TestRepo) -> Vec<String> {
    let listed = work.git(&["config", "--local", "--name-only", "--list"]);
    listed.lines().map(str::to_string).collect()
}

/// Everything git keeps under the remote's name goes — its section with
/// every key, its refs and their reflogs, the upstreams and push remotes
/// naming it, the push mark — and the checkout mark, which git leaves, is
/// taken off with it. The other remote keeps everything it had.
#[tokio::test]
async fn the_remote_goes_with_its_refs_its_upstreams_and_both_marks() {
    let (_origin, _fork, mut work, only_there) = two_remotes();

    remove(&work, "fork").await.expect("removed");

    let keys = local_keys(&mut work);
    let left: Vec<&String> = keys
        .iter()
        .filter(|key| {
            key.starts_with("remote.fork.")
                || key.starts_with("branch.feat.")
                || *key == "branch.main.pushremote"
                || *key == "remote.pushdefault"
                || *key == "checkout.defaultremote"
        })
        .collect();
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(
        work.git(&["for-each-ref", "--format=%(refname)", "refs/remotes/"]),
        "refs/remotes/origin/main"
    );
    assert!(
        !work.path.join(".git/logs/refs/remotes/fork").exists(),
        "the reflogs go with the refs"
    );
    assert_eq!(
        work.git(&["rev-parse", "--abbrev-ref", "main@{upstream}"]),
        "origin/main"
    );
    let reachable = work.git(&["rev-list", "--all"]);
    assert!(
        !reachable.lines().any(|commit| commit == only_there),
        "a commit only the remote's refs held leaves the history here"
    );
}

/// A mark set for every repository is not this repository's to clear: it
/// stays, naming a remote that is gone.
#[tokio::test]
async fn a_mark_in_the_global_file_stays() {
    let (_origin, _fork, mut work, _) = two_remotes();
    work.git(&["config", "--global", "remote.pushDefault", "fork"]);
    work.git(&["config", "--global", "checkout.defaultRemote", "fork"]);

    remove_beside_global(&work, "fork").await.expect("removed");

    assert_eq!(
        work.git(&["config", "--global", "remote.pushDefault"]),
        "fork"
    );
    assert_eq!(
        work.git(&["config", "--global", "checkout.defaultRemote"]),
        "fork"
    );
}

/// The checkout mark comes off only where it names the remote removed, the
/// name taken as it is: a dot in it is no pattern matching another name.
#[tokio::test]
async fn the_checkout_mark_comes_off_only_naming_the_remote_itself() {
    let (origin, mut work) = origin_and_clone();
    work.git(&["remote", "add", "my.fork", &origin.file_url()]);
    work.git(&["remote", "add", "myxfork", &origin.file_url()]);
    work.git(&["config", "checkout.defaultRemote", "myxfork"]);

    remove(&work, "my.fork").await.expect("removed");

    assert_eq!(work.git(&["config", "checkout.defaultRemote"]), "myxfork");
    assert!(!work.git_ok(&["config", "remote.my.fork.url"]));
}

/// git removes only a remote this repository's own file defines: one of
/// the global file is refused, and the mark here stays.
#[tokio::test]
async fn a_remote_the_global_file_defines_is_refused() {
    let (_origin, mut work) = origin_and_clone();
    work.git(&[
        "config",
        "--global",
        "remote.everywhere.url",
        "file:///nowhere",
    ]);
    work.git(&["config", "checkout.defaultRemote", "everywhere"]);
    assert!(
        work.git(&["remote"])
            .lines()
            .any(|name| name == "everywhere"),
        "git lists it"
    );

    remove_beside_global(&work, "everywhere")
        .await
        .expect_err("not this repository's");

    assert_eq!(
        work.git(&["config", "checkout.defaultRemote"]),
        "everywhere"
    );
}

/// A partial clone fetches what it lacks from the remote
/// `extensions.partialClone` names. git removes that remote all the same
/// and leaves the key naming it.
#[tokio::test]
async fn a_partial_clones_remote_leaves_the_key_naming_it() {
    let (_origin, _fork, mut work, _) = two_remotes();
    work.git(&["config", "remote.fork.promisor", "true"]);
    work.git(&["config", "extensions.partialClone", "fork"]);

    remove(&work, "fork").await.expect("removed");

    assert_eq!(work.git(&["config", "extensions.partialClone"]), "fork");
    assert!(!work.git_ok(&["config", "remote.fork.promisor"]));
}

/// Through the session: the press takes the rows the last listing had
/// under the remote's name — not those of another remote whose name it
/// starts with — and the listing behind the write has none of them.
#[tokio::test(flavor = "multi_thread")]
async fn the_rows_go_at_the_press_and_the_listing_behind_agrees() {
    let (origin, _fork, mut work, _) = two_remotes();
    work.git(&["remote", "add", "forked", &origin.file_url()]);
    work.git(&["fetch", "forked"]);
    let (sink, session) = opened(&work).await;
    sink.opening_settled(&session).await;

    let asked = session
        .submit(RemoteWrite::RemoveRemote {
            name: "fork".into(),
        })
        .expect("accepted");
    let mut removes = asked.removes.clone();
    removes.sort_by_key(|removed| format!("{removed:?}"));
    assert_eq!(
        removes,
        [
            Removed::RemoteBranch("fork/feat".into()),
            Removed::RemoteBranch("fork/side".into()),
        ]
    );
    assert_eq!(write_answer(&sink, asked.id).await, None);
    assert!(write_settled(&sink, asked.id).await.is_empty());
    session.close_and_wait().await;

    // `forked/HEAD` too where the fetch made one (git 2.48 on), which the
    // minimum does not.
    let left = work.git(&["for-each-ref", "--format=%(refname)", "refs/remotes/"]);
    let left: Vec<&str> = left.lines().filter(|r| !r.ends_with("/HEAD")).collect();
    assert_eq!(
        left,
        ["refs/remotes/forked/main", "refs/remotes/origin/main"]
    );
}

async fn listed(work: &TestRepo) -> Vec<Discard> {
    let (exec, cancel) = env();
    discards::read_repo(&exec, &work.path, None, &cancel)
        .await
        .expect("read the discard log")
}

fn removed_entry(found: &[Discard]) -> &Discard {
    let mut removed = found
        .iter()
        .filter(|entry| entry.kind == DiscardKind::RemovedRemote);
    let entry = removed.next().expect("the remove is listed");
    assert!(removed.next().is_none(), "listed once");
    entry
}

fn removed_remote(entry: &Discard) -> &RemovedRemote {
    match &entry.parts[..] {
        [part] => match &part.restore {
            Restore::Remote(remote) => remote,
            other => panic!("not a remote: {other:?}"),
        },
        parts => panic!("one part, not {}", parts.len()),
    }
}

/// Removes `name` as the write does, and notes what went.
async fn remove_and_record(work: &TestRepo, name: &str) {
    let (exec, cancel) = env();
    let before = discards::remote_before(&exec, &work.path, name, &cancel)
        .await
        .expect("read the remote");
    remote::remove(&exec, &work.path, name, &cancel)
        .await
        .expect("removed");
    discards::record_remote_remove(&exec, &work.path, &work.path.join(".git"), &before, &cancel)
        .await
        .expect("note the remove");
}

async fn restore(work: &TestRepo, entry: &Discard) -> Result<(), platitude_core::GitError> {
    let (exec, cancel) = env();
    discards::restore(&exec, &work.path, &entry.parts[0].restore, &cancel)
        .await
        .map(drop)
}

/// What the remove touches in this repository's own file: the remote's
/// keys in their order, then the rest of what named it, sorted — a
/// restore writes those back into sections of their own.
fn touched_keys(work: &mut TestRepo) -> (Vec<String>, Vec<String>) {
    let listed = work.git(&["config", "--local", "--list"]);
    let (own, mut rest): (Vec<String>, Vec<String>) = listed
        .lines()
        .filter(|line| {
            line.starts_with("remote.fork.")
                || line.starts_with("branch.")
                || line.starts_with("remote.pushdefault=")
                || line.starts_with("checkout.defaultremote=")
        })
        .map(str::to_string)
        .partition(|line| line.starts_with("remote.fork."));
    rest.sort();
    (own, rest)
}

fn fork_refs(work: &mut TestRepo) -> String {
    work.git(&[
        "for-each-ref",
        "--format=%(refname) %(objectname) %(symref)",
        "refs/remotes/fork/",
    ])
}

/// The remove goes on the record, through the session: one entry under the
/// remote's name and its URL, holding no commit of the remote's — nothing
/// to draw — and the restore puts back the remote with every key in its
/// order, its upstreams, its push remote and both marks; not its refs, which
/// a fetch reads again. The entry is then gone from the log.
#[tokio::test(flavor = "multi_thread")]
async fn the_record_brings_the_remote_back_with_what_named_it_and_a_fetch_its_refs() {
    let (_origin, fork, mut work, only_there) = two_remotes();
    let keys = touched_keys(&mut work);
    let (sink, session) = opened(&work).await;
    sink.opening_settled(&session).await;

    let asked = session
        .submit(RemoteWrite::RemoveRemote {
            name: "fork".into(),
        })
        .expect("accepted");
    assert_eq!(write_answer(&sink, asked.id).await, None);
    assert_eq!(
        work.git(&["log", "-1", "--format=%P", discards::RECORD_REF]),
        "",
        "the note stands on nothing"
    );

    let found = listed(&work).await;
    let entry = removed_entry(&found);
    assert_eq!((entry.name.as_str(), entry.remote.as_str()), ("fork", ""));
    assert_eq!(removed_remote(entry).url(), fork.file_url());
    assert!(entry.lost().is_empty(), "{:?}", entry.lost());
    assert_eq!(entry.parts[0].drawn_tip(), None, "nothing to draw");
    assert_eq!(entry.parts[0].fetched_after(), Some("fork"));
    let id = session
        .submit(ElsewhereWrite::RestoreDiscard {
            parts: entry.parts.clone(),
        })
        .map(|asked| asked.id)
        .expect("the restore is accepted");
    assert_eq!(write_answer(&sink, id).await, None);
    session.close_and_wait().await;

    assert_eq!(touched_keys(&mut work), keys);
    assert_eq!(fork_refs(&mut work), "", "the refs are a fetch's to read");
    assert!(
        listed(&work)
            .await
            .iter()
            .all(|entry| entry.kind != DiscardKind::RemovedRemote),
        "the restore is noted"
    );
    work.git(&["fetch", "--quiet", "fork"]);
    assert_eq!(
        work.git(&["rev-parse", "--abbrev-ref", "feat@{upstream}"]),
        "fork/feat"
    );
    assert_eq!(work.git(&["rev-parse", "fork/side"]), only_there);
}

/// A remote of the name added since turns the restore down, and nothing of
/// the old one is written beside it.
#[tokio::test]
async fn a_remote_of_the_name_added_since_turns_the_restore_down() {
    let (_origin, _fork, mut work, _) = two_remotes();
    remove_and_record(&work, "fork").await;
    work.git(&["remote", "add", "fork", "file:///elsewhere"]);
    let found = listed(&work).await;

    let refused = restore(&work, removed_entry(&found))
        .await
        .expect_err("the name is taken");

    let platitude_core::GitError::Withheld { report, .. } = refused else {
        panic!("refused before git: {refused}");
    };
    assert_eq!(
        (report.kind, report.remote.as_str()),
        (platitude_core::ReportKind::RestoreRemoteTaken, "fork")
    );
    assert_eq!(
        work.git(&["config", "--local", "--get-all", "remote.fork.url"]),
        "file:///elsewhere"
    );
    assert!(!work.git_ok(&["config", "branch.feat.remote"]));
}

/// Any key of the name in this repository's own file turns the restore
/// down, a URL or not — `git remote add` refuses the name over it too —
/// and nothing is written into that section.
#[tokio::test]
async fn a_key_of_the_name_left_here_turns_the_restore_down_as_git_remote_add() {
    let (_origin, _fork, mut work, _) = two_remotes();
    remove_and_record(&work, "fork").await;
    work.git(&["config", "remote.fork.prune", "true"]);
    assert!(!work.git_ok(&["remote", "add", "fork", "file:///elsewhere"]));
    let found = listed(&work).await;

    restore(&work, removed_entry(&found))
        .await
        .expect_err("the name is taken");

    assert_eq!(
        work.git(&["config", "--local", "--get-regexp", r"^remote\.fork\."]),
        "remote.fork.prune true"
    );
}

/// A remote whose name holds a dot is read, noted and put back by its own
/// keys alone — not those of a remote whose name it starts with, nor of
/// one whose name starts with it.
#[tokio::test]
async fn a_name_with_a_dot_takes_and_brings_back_its_own_keys_alone() {
    let (_origin, fork, mut work, _) = two_remotes();
    for name in ["fork.old", "fork.old.mirror"] {
        work.git(&["remote", "add", name, &fork.file_url()]);
    }
    let keys = |work: &mut TestRepo, pattern: &str| {
        work.git(&["config", "--local", "--get-regexp", pattern])
    };
    let around = r"^remote\.fork(\.old\.mirror)?\.[^.]*$";
    let own = r"^remote\.fork\.old\.[^.]*$";
    let kept = keys(&mut work, around);
    let before = keys(&mut work, own);
    remove_and_record(&work, "fork.old").await;
    assert!(!work.git_ok(&["config", "--local", "--get-regexp", own]));
    assert_eq!(keys(&mut work, around), kept);
    let found = listed(&work).await;

    restore(&work, removed_entry(&found))
        .await
        .expect("restored");

    assert_eq!(keys(&mut work, own), before);
    assert_eq!(keys(&mut work, around), kept);
}

/// What took the place of what named the remote since stays: an upstream
/// set again, a push remote and a mark naming another — and what nothing
/// took comes back beside it.
#[tokio::test]
async fn what_took_the_place_since_stays() {
    let (_origin, _fork, mut work, _) = two_remotes();
    remove_and_record(&work, "fork").await;
    work.git(&["branch", "--set-upstream-to=origin/main", "feat"]);
    work.git(&["config", "branch.main.pushRemote", "origin"]);
    work.git(&["config", "remote.pushDefault", "origin"]);
    let found = listed(&work).await;

    restore(&work, removed_entry(&found))
        .await
        .expect("restored");

    assert_eq!(
        work.git(&["rev-parse", "--abbrev-ref", "feat@{upstream}"]),
        "origin/main"
    );
    assert_eq!(work.git(&["config", "branch.main.pushRemote"]), "origin");
    assert_eq!(work.git(&["config", "remote.pushDefault"]), "origin");
    assert_eq!(work.git(&["config", "checkout.defaultRemote"]), "fork");
    assert_eq!(work.git(&["config", "remote.fork.tagOpt"]), "--no-tags");
}
