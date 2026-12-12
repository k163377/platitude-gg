//! Read off real reflogs (`discards::read_repo`): which lines count, what each
//! left only the old tip holding, the name a restore would take, and that a
//! move which left nothing behind is no entry.

use super::{oid, one, read, read_at, restores, same_dir};
use crate::support::TestRepo;
use platitude_core::discards::{self, DiscardKind, Look, Restore};
use platitude_core::process::GitCommand;

/// A reset, an amend, a branch set by hand and a detached HEAD left behind,
/// each taking commits off; and the commits and merges in between, which
/// take nothing. Each is in its branch's reflog and HEAD's both, and is one
/// entry.
#[tokio::test]
async fn each_move_off_a_tip_is_one_entry_with_what_only_it_held() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "c1");
    let c2 = repo.commit_file_id("a.txt", "2\n", "c2");
    let c3 = repo.commit_file_id("a.txt", "3\n", "c3");
    repo.git(&["reset", "--hard", "HEAD~1"]);
    repo.git(&["commit", "--amend", "-m", "c2 again"]);
    repo.git(&["branch", "topic"]);
    repo.git(&["switch", "topic"]);
    let t1 = repo.commit_file_id("b.txt", "1\n", "t1");
    repo.git(&["switch", "main"]);
    repo.git(&["branch", "--force", "topic", "main"]);
    repo.git(&["switch", "--detach", "HEAD"]);
    let d1 = repo.commit_file_id("c.txt", "1\n", "d1");
    repo.git(&["switch", "main"]);

    let found = read(&repo).await;
    assert_eq!(found.len(), 4, "{found:#?}");

    let reset = one(&found, DiscardKind::Reset);
    assert_eq!(
        (reset.name.as_str(), reset.parts[0].tip),
        ("main", oid(&c3))
    );
    assert_eq!(
        reset.lost(),
        vec![oid(&c3), oid(&c2)],
        "c2 went with the amend after it"
    );

    let amend = one(&found, DiscardKind::Amend);
    assert_eq!(
        (amend.parts[0].tip, amend.lost()),
        (oid(&c2), vec![oid(&c2)])
    );

    let moved = one(&found, DiscardKind::Moved);
    assert_eq!(
        (moved.name.as_str(), moved.lost()),
        ("topic", vec![oid(&t1)])
    );

    let left = one(&found, DiscardKind::LeftDetached);
    assert_eq!(
        (left.parts[0].tip, left.lost(), left.worktree.as_str()),
        (oid(&d1), vec![oid(&d1)], "")
    );
}

/// An older stash entry holds the commit it stood on as the newest does: a
/// move off a tip one of them stands on took nothing.
#[tokio::test]
async fn a_tip_an_older_stash_stands_on_was_not_taken() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "c1");
    repo.commit_file("a.txt", "2\n", "c2");
    repo.write_file("w.txt", "on c2\n");
    repo.git(&["stash", "push", "--include-untracked"]);
    repo.git(&["reset", "--hard", "HEAD~1"]);
    repo.write_file("w.txt", "on c1\n");
    repo.git(&["stash", "push", "--include-untracked"]);

    let found = read(&repo).await;
    assert!(
        found.iter().all(|entry| entry.kind != DiscardKind::Reset),
        "{found:#?}"
    );
}

/// A part whose commit this repository never had is drawn nowhere and
/// waits for no walk: its restore is git's to refuse.
#[tokio::test]
async fn a_tag_whose_object_is_not_here_is_absent() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "c1");
    let dir = super::git_dir(&repo);
    let elsewhere = discards::TagBefore {
        name: "v9".to_string(),
        object: oid("1234567890123456789012345678901234567890"),
        commit: None,
    };
    let (executor, cancel) = crate::support::exec::env();
    discards::record_tag_delete(
        &executor,
        &repo.path,
        &dir,
        None,
        Some(("origin", &elsewhere)),
        &cancel,
    )
    .await
    .expect("record the delete");

    let found = read(&repo).await;
    let tag = one(&found, DiscardKind::DeletedRemoteTag);
    assert_eq!(tag.parts[0].look, Look::Absent);
}

/// A move's commits come back as a branch at the old tip: under the
/// branch's own name where that is free, else with the suffix — and a
/// detached HEAD's under `detached-pgg-restored`.
#[tokio::test]
async fn a_move_comes_back_as_a_branch_named_clear_of_the_ones_here() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "c1");
    let c2 = repo.commit_file_id("a.txt", "2\n", "c2");
    repo.git(&["reset", "--hard", "HEAD~1"]);
    repo.git(&["branch", "main-pgg-restored"]);
    repo.git(&["switch", "--detach", "HEAD"]);
    repo.commit_file("c.txt", "1\n", "d1");
    repo.git(&["switch", "main"]);

    let found = read(&repo).await;
    let reset = one(&found, DiscardKind::Reset);
    assert_eq!(
        restores(reset),
        vec![&Restore::Branch {
            name: "main-pgg-restored-1".to_string(),
            tip: oid(&c2),
            upstream: None,
        }]
    );
    let left = one(&found, DiscardKind::LeftDetached);
    assert!(
        matches!(restores(left)[..], [Restore::Branch { name, .. }] if name == "detached-pgg-restored"),
        "{left:#?}"
    );
}

/// A branch's reflog goes with the branch; HEAD's keeps its moves, named
/// for the branch by the checkout that left it — whose name is free again.
#[tokio::test]
async fn a_move_on_a_branch_deleted_since_is_read_off_heads_reflog() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "c1");
    repo.git(&["switch", "-c", "feature"]);
    let f1 = repo.commit_file_id("f.txt", "1\n", "f1");
    let f2 = repo.commit_file_id("f.txt", "2\n", "f2");
    repo.git(&["reset", "--hard", "HEAD~1"]);
    repo.git(&["switch", "main"]);
    repo.git(&["branch", "--delete", "--force", "feature"]);

    let found = read(&repo).await;
    let reset = one(&found, DiscardKind::Reset);
    assert_eq!(
        (reset.name.as_str(), reset.lost()),
        ("feature", vec![oid(&f2), oid(&f1)])
    );
    assert!(
        matches!(restores(reset)[..], [Restore::Branch { name, .. }] if name == "feature"),
        "{reset:#?}"
    );
}

/// Another worktree's HEAD is read from this one, and this one's from
/// it: what it left detached is one entry, named for it — and saying where it
/// stands — where it is not the worktree read from; and the commit its
/// detached HEAD stands on, which no branch holds, is no one's loss.
#[tokio::test]
async fn another_worktrees_detached_head_is_read_from_either_worktree() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "c1");
    let side = repo.path.with_file_name("side");
    repo.git(&[
        "worktree",
        "add",
        "--detach",
        &side.to_string_lossy(),
        "HEAD",
    ]);
    repo.git_in(&side, &["commit", "--allow-empty", "-m", "d1"]);
    repo.git_in(&side, &["commit", "--allow-empty", "-m", "d2"]);
    let d2 = repo.git_in(&side, &["rev-parse", "HEAD"]);
    repo.git_in(&side, &["switch", "--detach", "HEAD~1"]);

    for (from, named, at) in [
        (repo.path.clone(), "side", Some(&side)),
        (side.clone(), "", None),
    ] {
        let found = read_at(&from).await;
        assert_eq!(found.len(), 1, "{found:#?}");
        let left = one(&found, DiscardKind::LeftDetached);
        assert_eq!(
            (left.worktree.as_str(), left.lost()),
            (named, vec![oid(&d2)]),
            "read from {from:?}: d1 is side's HEAD"
        );
        let stands = at.map_or(left.worktree_path.is_empty(), |dir| {
            same_dir(&left.worktree_path, dir)
        });
        assert!(stands, "read from {from:?}: {left:#?}");
    }
}

/// A move off a tip another ref still holds took nothing, and is no entry.
#[tokio::test]
async fn a_tip_another_ref_holds_is_no_entry() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "c1");
    repo.commit_file("a.txt", "2\n", "c2");
    repo.git(&["branch", "keep"]);
    repo.git(&["reset", "--hard", "HEAD~1"]);

    let found = read(&repo).await;
    assert!(found.is_empty(), "keep still reaches c2: {found:#?}");
}

/// What git itself does behind the fixed command lines the tests above
/// pass — left to the full gate (rules-refs/core.md `periodic`).
mod periodic {
    use super::*;

    /// The rebase a pull runs is a rebase like any other, though git writes it
    /// behind the pull's own command line (`pull --no-edit (finish): …`).
    #[tokio::test]
    #[ignore = "the reflog line git writes behind a pull's rebase: not worth the pre-merge run"]
    async fn the_rebase_a_pull_runs_is_listed() {
        let (_bare, mut work) = crate::support::remote::origin_and_clone();
        work.commit_file("t.txt", "theirs\n", "theirs");
        work.git(&["push", "--set-upstream", "origin", "main"]);
        work.git(&["reset", "--hard", "HEAD~1"]);
        let mine = work.commit_file_id("m.txt", "mine\n", "mine");
        work.git(&["-c", "pull.rebase=true", "pull", "--no-edit"]);

        let found = read(&work).await;
        let rebase = one(&found, DiscardKind::Rebase);
        assert_eq!(
            (rebase.name.as_str(), rebase.lost()),
            ("main", vec![oid(&mine)])
        );
    }
}

/// More moves than a command line holds ids of (Windows ends one at 32 767
/// characters, 799 ids): every old tip is walked, by one git, and asked
/// about by one more — a reset a commit down a chain, each leaving what the
/// one before it left and its own tip on top.
#[tokio::test]
async fn tips_past_a_command_lines_length_are_walked_by_one_git() {
    const MOVES: usize = 820;
    let mut repo = TestRepo::init();
    let root = repo.commit_file_id("a.txt", "1\n", "root");
    let (executor, log, cancel) = crate::support::exec::logged();
    // The chain, off the root, in one git: `chain[0]` is its tip.
    let mut stream = String::new();
    for at in 1..=MOVES {
        let message = format!("c{at}");
        stream.push_str(&format!(
            "commit refs/heads/pile\ncommitter t <t@example.invalid> {} +0000\ndata {}\n{message}\n",
            1_700_000_000 + at,
            message.len(),
        ));
        if at == 1 {
            stream.push_str(&format!("from {root}\n"));
        }
        stream.push('\n');
    }
    let import = GitCommand::new()
        .cwd(&repo.path)
        .args(["fast-import", "--quiet"])
        .input(stream.into_bytes());
    executor.run(import, &cancel).await.expect("the chain");
    let listed = repo.git(&["rev-list", "pile", "--"]);
    let chain: Vec<&str> = listed.lines().collect();
    assert_eq!(chain.len(), MOVES + 1, "the chain and the root");
    // `main` up to the tip, then down a commit at a time to the root, each
    // step a transaction of its own — a line of its own in the reflog, under
    // a reset's words — and the chain's own branch gone at the end.
    let mut steps = format!(
        "start\nupdate refs/heads/main {} {root}\ncommit\n",
        chain[0]
    );
    for pair in chain.windows(2) {
        steps.push_str(&format!(
            "start\nupdate refs/heads/main {} {}\ncommit\n",
            pair[1], pair[0]
        ));
    }
    steps.push_str("start\ndelete refs/heads/pile\ncommit\n");
    let moved = GitCommand::new()
        .cwd(&repo.path)
        .args(["update-ref", "-m", "reset: moving to HEAD~1", "--stdin"])
        .input(steps.into_bytes());
    executor.run(moved, &cancel).await.expect("the moves");
    let before = log.displays().len();

    let found = discards::read_repo(&executor, &repo.path, Some(2000), &cancel)
        .await
        .expect("read the reflogs and the record");

    assert_eq!(found.len(), MOVES, "each step down is an entry");
    assert!(found.iter().all(|entry| entry.kind == DiscardKind::Reset));
    let lost: Vec<usize> = found.iter().map(|entry| entry.lost().len()).collect();
    assert_eq!(
        (lost.iter().min(), lost.iter().max()),
        (Some(&1), Some(&MOVES)),
        "the last step left one commit, the first the whole chain"
    );
    let tip = found
        .iter()
        .find(|entry| entry.lost().len() == MOVES)
        .expect("the first step down");
    let whole: std::collections::HashSet<String> =
        tip.lost().iter().map(|oid| oid.to_hex()).collect();
    assert_eq!(
        whole,
        chain[..MOVES].iter().map(|hex| hex.to_string()).collect(),
        "every commit of the chain, the root left out"
    );
    let asked: Vec<String> = log.displays().split_off(before);
    let of = |needle: &str| asked.iter().filter(|line| line.contains(needle)).count();
    assert_eq!(
        (of("rev-list"), of("--parents"), of("--no-walk")),
        (2, 1, 1),
        "{asked:#?}"
    );
}
