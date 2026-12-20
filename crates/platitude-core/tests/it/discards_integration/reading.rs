//! Read off real reflogs (`discards::read_repo`): which lines count, what each
//! left only the old tip holding, the name a restore would take, and that a
//! move which left nothing behind is no entry.

use super::{git_dir, oid, one, read, read_at, restores, same_dir};
use crate::support::TestRepo;
use crate::support::exec::{dated, env};
use platitude_core::discards::{self, DiscardKind, Look, Restore};
use platitude_core::process::{GitCommand, GitExecutor};
use tokio_util::sync::CancellationToken;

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

    /// A lock answers for the folder: git lists the worktree as one that
    /// stands and does not look. Unlocked, the same folder is missed.
    #[tokio::test]
    #[ignore = "what git looks at to list a locked worktree: not worth the pre-merge run"]
    async fn git_lists_a_locked_worktree_whose_folder_is_gone() {
        let mut repo = TestRepo::init();
        repo.commit_file("a.txt", "1\n", "c1");
        let side = repo.path.with_file_name("side");
        let side = side.to_string_lossy();
        repo.git(&["worktree", "add", "--detach", &side, "HEAD"]);
        repo.git(&["worktree", "lock", &side]);
        std::fs::remove_dir_all(&*side).unwrap();

        let (executor, cancel) = env();
        for locked in [true, false] {
            if !locked {
                repo.git(&["worktree", "unlock", &side]);
            }
            let listed = platitude_core::worktrees::load(&executor, &repo.path, &cancel)
                .await
                .unwrap();
            let side = listed.iter().find(|entry| !entry.main).expect("listed");
            assert_eq!((side.locked, side.prunable), (locked, !locked));
        }
    }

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

/// Three moments a repository's lines are written at, and the one a read
/// starts from: [`FAR`] and [`THEN`] before it, [`LATELY`] after.
const FAR: i64 = 1_700_000_000;
const THEN: i64 = 1_700_500_000;
const SINCE: i64 = 1_700_800_000;
const LATELY: i64 = 1_700_900_000;

/// An executor whose commits and reflog lines are written at `at`.
fn written(at: i64) -> GitExecutor {
    dated(&format!("{at} +0000"))
}

/// A git of `executor`'s in the repository, `input` on its stdin.
async fn fed(executor: &GitExecutor, repo: &TestRepo, args: &[&str], input: String) {
    let cmd = GitCommand::new()
        .cwd(&repo.path)
        .args(args.iter().copied())
        .input(input.into_bytes());
    executor
        .run(cmd, &CancellationToken::new())
        .await
        .expect("git with its input");
}

/// `main` on a root and a commit on it, and `side` on two commits of its
/// own off the root, written at [`FAR`]: the root, `main`'s tip, `side`'s
/// first commit and its tip.
async fn two_lines_of_history(repo: &mut TestRepo, side: &str) -> [String; 4] {
    let by = format!("committer t <t@example.invalid> {FAR} +0000");
    let stream = format!(
        "commit refs/heads/main\nmark :1\n{by}\ndata 4\nroot\nM 100644 inline a.txt\ndata 2\n1\n\n\
         commit refs/heads/main\n{by}\ndata 2\nc1\n\n\
         commit refs/heads/{side}\n{by}\ndata 2\nx1\nfrom :1\n\n\
         commit refs/heads/{side}\n{by}\ndata 2\nx2\n\n"
    );
    fed(&written(FAR), repo, &["fast-import", "--quiet"], stream).await;
    let ids = repo.git(&["rev-parse", "main~1", "main", &format!("{side}~1"), side]);
    let mut ids = ids.lines().map(str::to_string);
    std::array::from_fn(|_| ids.next().expect("four commits"))
}

/// `lines` reflog lines no read asks about, written by `executor` in as few
/// gits as go: a hundred branches moved together, back and forth between
/// `a` and `b`, under a commit's words.
async fn filler(executor: &GitExecutor, repo: &TestRepo, lines: usize, a: &str, b: &str) {
    let mut steps = String::new();
    for turn in 0..lines.div_ceil(100) {
        steps.push_str("start\n");
        for branch in 0..100 {
            let to = if turn % 2 == 0 { a } else { b };
            steps.push_str(&format!("update refs/heads/fill-{branch} {to}\n"));
        }
        steps.push_str("commit\n");
    }
    fed(
        executor,
        repo,
        &["update-ref", "-m", "commit: work", "--stdin"],
        steps,
    )
    .await;
}

/// A branch deleted and `main` moved back long before the moment, and the
/// same again after it: the read since the moment lists the two after, each
/// as the whole read lists it, the moment's own second among them.
#[tokio::test]
async fn a_read_since_a_moment_lists_what_was_taken_since_as_the_whole_read_does() {
    let mut repo = TestRepo::init();
    let [_, c1, x1, x2] = two_lines_of_history(&mut repo, "gone-then").await;
    let cancel = CancellationToken::new();
    fed(
        &written(FAR),
        &repo,
        &["branch", "gone-now", &x1],
        String::new(),
    )
    .await;
    let dir = git_dir(&repo);
    // `main` stands on c1: up to x2 and back, then onto x1 and back.
    for (at, branch, tip) in [(THEN, "gone-then", &x2), (LATELY, "gone-now", &x1)] {
        let when = written(at);
        let before = discards::branch_before(&when, &repo.path, branch, &cancel)
            .await
            .expect("read the branch")
            .expect("the branch is there");
        fed(
            &when,
            &repo,
            &["branch", "--delete", "--force", branch],
            String::new(),
        )
        .await;
        discards::record_branch_delete(&when, &repo.path, &dir, &before, None, &cancel)
            .await
            .expect("note the delete");
        let moved = ["update-ref", "-m", "reset: moving to x", "refs/heads/main"];
        fed(
            &when,
            &repo,
            &[&moved[..], &[tip.as_str()]].concat(),
            String::new(),
        )
        .await;
        fed(
            &when,
            &repo,
            &[&moved[..], &[c1.as_str()]].concat(),
            String::new(),
        )
        .await;
    }
    let (executor, _) = env();

    let whole = discards::read_repo(&executor, &repo.path, Some(2000), &cancel)
        .await
        .expect("the whole read");
    let times: Vec<i64> = whole.iter().map(|entry| entry.at).collect();
    assert_eq!(times, vec![LATELY, LATELY, THEN, THEN], "{whole:#?}");

    for (since, listed) in [(SINCE, 2), (LATELY, 2), (LATELY + 1, 0), (THEN, 4)] {
        let recent = discards::read_since(&executor, &repo.path, Some(2000), since, &cancel)
            .await
            .expect("the read since");
        assert_eq!(recent, whole[..listed], "since {since}");
    }
}

/// What the whole read lists at or after `since`.
async fn whole_since(repo: &TestRepo, since: i64) -> Vec<discards::Discard> {
    let (executor, cancel) = env();
    let whole = discards::read_repo(&executor, &repo.path, None, &cancel)
        .await
        .expect("the whole read");
    whole
        .into_iter()
        .filter(|entry| entry.at >= since)
        .collect()
}

/// A branch and a detached HEAD untouched since long before every other
/// line of the reflogs, both moved after the moment: what each moved off is
/// the line under its move, further back than the first lines a read since
/// asks for — asked for apart, the two side by side, the branch by its full
/// name and HEAD by its own.
#[tokio::test]
async fn the_line_a_move_stands_on_is_found_however_far_back_it_lies() {
    let mut repo = TestRepo::init();
    let [root, c1, x1, x2] = two_lines_of_history(&mut repo, "quiet").await;
    let far = written(FAR);
    // HEAD off every branch, on a commit of its own.
    let detach = ["checkout", "--quiet", "--detach", &x1];
    fed(&far, &repo, &detach, String::new()).await;
    let alone = ["commit", "--quiet", "--allow-empty", "-m", "d1"];
    fed(&far, &repo, &alone, String::new()).await;
    let d1 = repo.git(&["rev-parse", "HEAD"]).trim().to_string();
    filler(&written(THEN), &repo, 4_200, &root, &c1).await;
    let lately = written(LATELY);
    let moved = [
        "update-ref",
        "-m",
        "reset: moving to HEAD~2",
        "refs/heads/quiet",
        &root,
    ];
    fed(&lately, &repo, &moved, String::new()).await;
    fed(
        &lately,
        &repo,
        &["checkout", "--quiet", "main"],
        String::new(),
    )
    .await;
    let (executor, log, cancel) = crate::support::exec::logged();

    let recent = discards::read_since(&executor, &repo.path, None, SINCE, &cancel)
        .await
        .expect("the read since");

    let reset = one(&recent, DiscardKind::Reset);
    let left = one(&recent, DiscardKind::LeftDetached);
    assert_eq!(
        (reset.name.as_str(), reset.lost()),
        ("quiet", vec![oid(&x2), oid(&x1)])
    );
    assert_eq!(left.lost(), vec![oid(&d1), oid(&x1)]);
    assert_eq!(recent, whole_since(&repo, SINCE).await);
    let asked = log.displays();
    let apart = |name: &str| {
        let ask = format!("--max-count=2 {name} --");
        asked.iter().filter(|line| line.contains(&ask)).count()
    };
    assert_eq!(
        (apart("refs/heads/quiet"), apart("HEAD")),
        (1, 1),
        "{asked:#?}"
    );
}

/// More refs moved after the moment than are asked for their line under
/// apart, each untouched since long before: one git reads their reflogs
/// for it, and no ref is asked by itself.
#[tokio::test]
async fn more_refs_short_of_their_line_under_than_are_asked_apart_are_read_by_one_git() {
    let mut repo = TestRepo::init();
    let [root, c1, x1, x2] = two_lines_of_history(&mut repo, "quiet-0").await;
    let quiet: Vec<String> = (0..20).map(|n| format!("refs/heads/quiet-{n}")).collect();
    let made: String = quiet[1..]
        .iter()
        .map(|name| format!("create {name} {x2}\n"))
        .collect();
    fed(&written(FAR), &repo, &["update-ref", "--stdin"], made).await;
    filler(&written(THEN), &repo, 4_200, &root, &c1).await;
    let moved: String = quiet
        .iter()
        .map(|name| format!("update {name} {root}\n"))
        .collect();
    let reset = ["update-ref", "-m", "reset: moving to HEAD~2", "--stdin"];
    fed(&written(LATELY), &repo, &reset, moved).await;
    let (executor, log, cancel) = crate::support::exec::logged();

    let recent = discards::read_since(&executor, &repo.path, None, SINCE, &cancel)
        .await
        .expect("the read since");

    assert_eq!(recent.len(), 20, "{recent:#?}");
    assert!(
        recent
            .iter()
            .all(|entry| entry.lost() == vec![oid(&x2), oid(&x1)]),
        "{recent:#?}"
    );
    assert_eq!(recent, whole_since(&repo, SINCE).await);
    let asked = log.displays();
    let reflogs: Vec<&String> = asked
        .iter()
        .filter(|line| line.contains("--walk-reflogs") && line.contains("refs/heads/quiet-"))
        .collect();
    assert_eq!(reflogs.len(), 1, "{asked:#?}");
    assert!(
        quiet
            .iter()
            .all(|name| reflogs[0].contains(&format!("{name} "))),
        "{asked:#?}"
    );
    assert!(!reflogs[0].contains("--max-count"), "{asked:#?}");
}

/// A day of more lines than a read since asks for first: it asks for more
/// until they reach back to the moment, and lists the move at the day's
/// start.
#[tokio::test]
async fn a_day_of_more_lines_than_the_first_ask_is_read_to_its_start() {
    let mut repo = TestRepo::init();
    let [root, c1, x1, x2] = two_lines_of_history(&mut repo, "early").await;
    let moved = [
        "update-ref",
        "-m",
        "reset: moving to HEAD~2",
        "refs/heads/early",
        &root,
    ];
    fed(&written(SINCE + 1), &repo, &moved, String::new()).await;
    filler(&written(LATELY), &repo, 4_200, &root, &c1).await;
    let (executor, log, cancel) = crate::support::exec::logged();

    let recent = discards::read_since(&executor, &repo.path, None, SINCE, &cancel)
        .await
        .expect("the read since");

    let reset = one(&recent, DiscardKind::Reset);
    assert_eq!(
        (reset.name.as_str(), reset.lost()),
        ("early", vec![oid(&x2), oid(&x1)])
    );
    let counts: Vec<bool> = ["--max-count=4096 ", "--max-count=16384 "]
        .iter()
        .map(|count| log.displays().iter().any(|line| line.contains(count)))
        .collect();
    assert_eq!(counts, vec![true, true], "{:#?}", log.displays());
}
