//! Commit and amend on real repositories. What an amend does to HEAD is
//! git's own, and is in [`periodic`].

// Test scaffolding may panic; `allow-*-in-tests` only covers `#[test]` fns.
#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use crate::support::exec::{env, unheld};
use crate::support::{TestRepo, info, oid};
use platitude_core::GitError;
use platitude_core::branch;
use platitude_core::commit::{self, CommitOptions};
use platitude_core::report::ReportKind;

#[tokio::test]
async fn commits_staged_content_with_a_multiline_message() {
    let mut repo = TestRepo::init();
    repo.commit_file("seed.txt", "seed\n", "root");
    repo.write_file("a.txt", "content\n");
    repo.git(&["add", "--", "a.txt"]);
    let (exec, cancel) = env();
    let repo_info = info(&repo).await;

    let before = repo.git(&["rev-parse", "HEAD"]);
    let message = "subject line\n\nbody with \"quotes\" and 日本語\n#not-a-comment\n";
    commit::commit(
        &exec,
        &repo_info,
        message,
        CommitOptions::default(),
        unheld(),
        &cancel,
    )
    .await
    .expect("commit");

    assert_ne!(repo.git(&["rev-parse", "HEAD"]), before, "HEAD moved");
    let stored = repo.git(&["log", "-1", "--format=%B"]);
    assert_eq!(stored, message.trim_end());
    assert_eq!(
        repo.git(&["show", "--name-only", "--format=", "HEAD"]),
        "a.txt"
    );
}

/// Reading HEAD back would put a second command behind the reply that can
/// fail on its own, and the write queue would report a commit that landed
/// as one that did not.
#[tokio::test]
async fn a_commit_asks_git_once_and_reads_nothing_back() {
    let mut repo = TestRepo::init();
    repo.commit_file("seed.txt", "seed\n", "root");
    repo.write_file("a.txt", "content\n");
    repo.git(&["add", "--", "a.txt"]);
    let (exec, log, cancel) = crate::support::exec::logged();
    let repo_info = info(&repo).await;

    commit::commit(
        &exec,
        &repo_info,
        "one command",
        CommitOptions::default(),
        unheld(),
        &cancel,
    )
    .await
    .expect("commit");

    let ran: Vec<String> = log
        .0
        .lock()
        .unwrap()
        .iter()
        .map(|(display, _)| display.clone())
        .collect();
    assert_eq!(ran.len(), 1, "one command and no read back: {ran:?}");
    assert!(ran[0].contains("commit"), "{ran:?}");
}

/// A commit that is empty on purpose (a release marker) takes a new
/// message like any other: git would refuse it as an amend that leaves the
/// commit empty, so the amend passes `--allow-empty` for one.
#[tokio::test]
async fn an_empty_commits_message_is_amended_on_its_own() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.git(&["commit", "--allow-empty", "-m", "chore: mark the release"]);
    let (exec, cancel) = env();
    let repo_info = info(&repo).await;

    commit::commit(
        &exec,
        &repo_info,
        "chore: mark the 1.0 release",
        CommitOptions {
            amend: true,
            ..Default::default()
        },
        unheld(),
        &cancel,
    )
    .await
    .expect("the message changes and nothing else");

    assert_eq!(
        repo.git(&["log", "-1", "--format=%s"]),
        "chore: mark the 1.0 release"
    );
    assert_eq!(repo.git(&["rev-list", "--count", "HEAD"]), "2");
    assert_eq!(
        repo.git(&["rev-parse", "HEAD^{tree}"]),
        repo.git(&["rev-parse", "HEAD~1^{tree}"]),
        "still a marker"
    );
}

/// What the commit button asks before an amend is pressed: whether what is
/// staged takes back all HEAD changed. Only then, of all the shapes an
/// amend can be pressed over.
#[tokio::test]
async fn an_amend_empties_only_a_commit_whose_changes_are_staged_back() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    let (exec, cancel) = env();
    let empties = async |repo: &TestRepo| {
        commit::amend_would_empty(&exec, &repo.path, &cancel)
            .await
            .expect("a read")
    };
    assert!(!empties(&repo).await, "a root commit");

    repo.commit_file("a.txt", "two\n", "change a");
    assert!(!empties(&repo).await, "nothing staged");
    repo.write_file("b.txt", "new\n");
    repo.git(&["add", "--", "b.txt"]);
    assert!(!empties(&repo).await, "something staged beside the change");
    repo.git(&["rm", "--cached", "--quiet", "--", "b.txt"]);
    repo.write_file("a.txt", "one\n");
    repo.git(&["add", "--", "a.txt"]);
    assert!(empties(&repo).await, "the change staged back");

    repo.git(&["reset", "--quiet", "--hard"]);
    repo.git(&["commit", "--allow-empty", "-m", "marker"]);
    assert!(
        !empties(&repo).await,
        "an empty HEAD: a message-only amend, let through"
    );
}

/// A mode change is a change with no lines: a HEAD that only made a file
/// executable takes a new message alone, staging the mode back empties it
/// as staging lines back does, and lines staged back over a mode left
/// changed do not.
#[tokio::test]
async fn an_amend_counts_a_mode_change_as_a_change() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.git(&["update-index", "--chmod=+x", "--", "a.txt"]);
    repo.git(&["commit", "-q", "-m", "make it executable"]);
    let (exec, cancel) = env();
    let empties = async |repo: &TestRepo| {
        commit::amend_would_empty(&exec, &repo.path, &cancel)
            .await
            .expect("a read")
    };
    // Its message amended alone: git takes the mode as the commit's change.
    let repo_info = info(&repo).await;
    commit::commit(
        &exec,
        &repo_info,
        "chore: make a.txt executable",
        CommitOptions {
            amend: true,
            ..Default::default()
        },
        unheld(),
        &cancel,
    )
    .await
    .expect("the message changes and nothing else");
    assert_eq!(
        repo.git(&["ls-tree", "HEAD", "--", "a.txt"])
            .split(' ')
            .next(),
        Some("100755")
    );

    repo.git(&["update-index", "--chmod=-x", "--", "a.txt"]);
    assert!(empties(&repo).await, "the mode staged back");

    // A HEAD of lines over the executable file, its lines staged back with
    // the mode left off: the index differs from HEAD's parent by the mode
    // alone. `--chmod` names the mode outright: a bare refresh would read it
    // off the file where `core.filemode` is on.
    repo.write_file("a.txt", "two\n");
    repo.git(&["update-index", "--chmod=+x", "--", "a.txt"]);
    repo.git(&["commit", "-q", "-m", "change a"]);
    repo.write_file("a.txt", "one\n");
    repo.git(&["update-index", "--chmod=-x", "--", "a.txt"]);
    assert!(
        !empties(&repo).await,
        "the lines staged back, the mode still changed"
    );
}

#[tokio::test]
async fn amend_without_a_message_keeps_the_old_one() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "keep me");
    repo.write_file("a.txt", "two\n");
    repo.git(&["add", "--", "a.txt"]);
    let (exec, cancel) = env();
    let repo_info = info(&repo).await;

    commit::commit(
        &exec,
        &repo_info,
        "",
        CommitOptions {
            amend: true,
            ..Default::default()
        },
        unheld(),
        &cancel,
    )
    .await
    .expect("amend --no-edit");
    assert_eq!(repo.git(&["log", "-1", "--format=%s"]), "keep me");
}

#[tokio::test]
async fn head_message_preserves_subject_and_body() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "subject");
    repo.git(&["commit", "--amend", "-m", "subject\n\nbody line\n"]);
    let (exec, cancel) = env();

    let message = commit::head_message(&exec, &repo.path, &cancel)
        .await
        .expect("head message")
        .expect("HEAD exists");
    assert_eq!(message, "subject\n\nbody line");
}

/// The two boxes read back as they were saved, through git and its
/// `--cleanup=whitespace`: an indented list opening the description keeps
/// the indent of its first line.
#[tokio::test]
async fn the_two_boxes_read_back_what_they_saved() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "subject");
    let (exec, cancel) = env();
    let repo_info = info(&repo).await;
    let boxes = (
        "reworded".to_string(),
        "  - a\n    - b\n\n  - c".to_string(),
    );

    commit::commit(
        &exec,
        &repo_info,
        &commit::join_message(&boxes.0, &boxes.1),
        CommitOptions {
            amend: true,
            ..CommitOptions::default()
        },
        unheld(),
        &cancel,
    )
    .await
    .expect("amend");

    let message = commit::head_message(&exec, &repo.path, &cancel)
        .await
        .expect("head message")
        .expect("HEAD exists");
    assert_eq!(commit::split_message(&message), boxes);
}

/// What the boxes take of a message is what saving them leaves, read off
/// git: a message recorded with blanks a save strips — by
/// `--cleanup=verbatim`, or by another tool — is saved as the boxes show it.
#[tokio::test]
async fn a_message_saved_as_the_boxes_took_it_is_the_one_they_showed() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "subject");
    let recorded = "s  \n\n \n  a \t\n\n\t\n\n  b\u{3000}\n\u{3000}\nc\u{3000}\n\n";
    repo.git(&["commit", "--amend", "--cleanup=verbatim", "-m", recorded]);
    let (exec, cancel) = env();
    let repo_info = info(&repo).await;
    let message = || commit::head_message(&exec, &repo.path, &cancel);
    let read = message().await.expect("head message").expect("HEAD exists");
    assert_eq!(
        read,
        recorded.trim_end_matches('\n'),
        "kept as it was given"
    );
    let boxes = commit::split_message(&read);

    commit::commit(
        &exec,
        &repo_info,
        &commit::join_message(&boxes.0, &boxes.1),
        CommitOptions {
            amend: true,
            ..CommitOptions::default()
        },
        unheld(),
        &cancel,
    )
    .await
    .expect("amend");

    let left = message().await.expect("head message").expect("HEAD exists");
    assert_eq!(left, format!("{}\n\n{}", boxes.0, boxes.1));
}

/// A reader's `i18n.logOutputEncoding` — set for a terminal that is not
/// UTF-8 — would have git re-encode every message `log` prints; the
/// executor pins it to UTF-8, which is what every reader here parses.
#[tokio::test]
async fn a_readers_log_output_encoding_does_not_reach_what_is_read() {
    let mut repo = TestRepo::init();
    repo.git(&["config", "i18n.logOutputEncoding", "shift_jis"]);
    repo.commit_file("a.txt", "one\n", "日本語の件名");
    let (exec, cancel) = env();

    let message = commit::head_message(&exec, &repo.path, &cancel)
        .await
        .expect("head message")
        .expect("HEAD exists");
    assert_eq!(message, "日本語の件名");
}

/// A reader's `i18n.commitEncoding` would stamp the commits made here
/// with an `encoding` header the bytes do not match: every message this
/// application writes is UTF-8, and the executor says so.
#[tokio::test]
async fn a_commit_made_here_is_utf_8_whatever_commit_encoding_says() {
    let mut repo = TestRepo::init();
    repo.commit_file("seed.txt", "seed\n", "root");
    repo.git(&["config", "i18n.commitEncoding", "shift_jis"]);
    repo.write_file("a.txt", "content\n");
    repo.git(&["add", "--", "a.txt"]);
    let (exec, cancel) = env();
    let repo_info = info(&repo).await;

    commit::commit(
        &exec,
        &repo_info,
        "日本語の件名",
        CommitOptions::default(),
        unheld(),
        &cancel,
    )
    .await
    .expect("commit");

    let object = repo.git_raw(&["cat-file", "commit", "HEAD"]);
    let text = String::from_utf8_lossy(&object);
    assert!(
        !text.contains("\nencoding "),
        "a UTF-8 commit carries no encoding header: {text}"
    );
    assert!(
        text.contains("日本語の件名"),
        "the message is the UTF-8 bytes that were written: {text}"
    );
}

/// A failed read must stay distinguishable from the blank prefill, or a
/// failure would blank a real message.
#[tokio::test]
async fn heads_message_and_author_on_an_unborn_branch_are_no_commit_not_an_error() {
    let repo = TestRepo::init();
    let (exec, cancel) = env();
    let message = commit::head_message(&exec, &repo.path, &cancel)
        .await
        .expect("asking is not an error");
    assert_eq!(message, None);
    let author = commit::head_author(&exec, &repo.path, &cancel)
        .await
        .expect("asking is not an error");
    assert_eq!(author, None);
}

/// HEAD's author twice: as recorded, which an amend keeps, and as
/// `.mailmap` spells it, which faces are drawn from.
#[tokio::test]
async fn heads_author_is_read_as_recorded_and_as_mailmap_spells_it() {
    let mut repo = TestRepo::init();
    repo.commit_file(
        ".mailmap",
        "Tanaka Yuki <yuki.tanaka@example.com> <yuki@old.example.com>\n",
        "map the old address",
    );
    repo.write_file("a.txt", "theirs\n");
    repo.git(&["add", "--", "a.txt"]);
    // `--author`: the harness pins the author through the environment.
    repo.git(&[
        "commit",
        "--author=Yuki Tanaka <yuki@old.example.com>",
        "-m",
        "written under the old address",
    ]);
    let (exec, cancel) = env();
    let author = commit::head_author(&exec, &repo.path, &cancel)
        .await
        .expect("head author")
        .expect("HEAD exists");
    assert_eq!(
        (author.name.as_str(), author.email.as_str()),
        ("Yuki Tanaka", "yuki@old.example.com")
    );
    assert_eq!(
        (author.shown_name.as_str(), author.shown_email.as_str()),
        ("Tanaka Yuki", "yuki.tanaka@example.com")
    );
}

/// People as `.mailmap` spells them, in one `check-mailmap` and in the order
/// asked: an old address it maps reads as the one the graph shows, one it
/// does not map reads as it is, and one with no address passes through.
#[tokio::test]
async fn people_are_read_as_mailmap_spells_them() {
    let mut repo = TestRepo::init();
    repo.commit_file(
        ".mailmap",
        "Tanaka Yuki <yuki.tanaka@example.com> <yuki@old.example.com>\n",
        "map the old address",
    );
    let (exec, cancel) = env();
    let person = |name: Option<&str>, email: Option<&str>| platitude_core::identity::Identity {
        name: name.map(str::to_string),
        email: email.map(str::to_string),
    };
    let people = [
        person(Some("Yuki Tanaka"), Some("yuki@old.example.com")),
        person(Some("Nobody"), None),
        person(Some("-Dash Person"), Some("dash@example.com")),
        person(None, Some("yuki@old.example.com")),
    ];
    let shown = platitude_core::identity::shown(&exec, &repo.path, &people, &cancel)
        .await
        .expect("check-mailmap");
    assert_eq!(
        shown,
        [
            person(Some("Tanaka Yuki"), Some("yuki.tanaka@example.com")),
            person(Some("Nobody"), None),
            person(Some("-Dash Person"), Some("dash@example.com")),
            person(Some("Tanaka Yuki"), Some("yuki.tanaka@example.com")),
        ],
        "a dash is no option"
    );
}

#[tokio::test]
async fn amending_keeps_the_author_until_reset_author_is_asked_for() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.write_file("a.txt", "theirs\n");
    repo.git(&["add", "--", "a.txt"]);
    // `--author`: the harness pins the author through the environment,
    // which config cannot outrank.
    repo.git(&[
        "commit",
        "--author=Other Person <other@example.com>",
        "-m",
        "written by someone else",
    ]);
    let (exec, cancel) = env();
    let info = info(&repo).await;

    commit::commit(
        &exec,
        &info,
        "reworded",
        CommitOptions {
            amend: true,
            ..Default::default()
        },
        unheld(),
        &cancel,
    )
    .await
    .expect("amend");
    let author = commit::head_author(&exec, &repo.path, &cancel)
        .await
        .expect("head author")
        .expect("HEAD exists");
    assert_eq!(author.name, "Other Person");
    assert_eq!(author.email, "other@example.com");

    commit::commit(
        &exec,
        &info,
        "mine now",
        CommitOptions {
            amend: true,
            reset_author: true,
            ..Default::default()
        },
        unheld(),
        &cancel,
    )
    .await
    .expect("amend --reset-author");
    let author = commit::head_author(&exec, &repo.path, &cancel)
        .await
        .expect("head author")
        .expect("HEAD exists");
    assert_eq!(author.name, "Test User");
    assert_eq!(author.email, "test@example.com");
}

/// A commit of `a.txt` the outside is set up to turn down, and what came
/// back. `set_up` runs on a repository with a root commit and `a.txt`
/// staged.
async fn refused_commit(set_up: impl FnOnce(&mut TestRepo)) -> (TestRepo, GitError) {
    let mut repo = TestRepo::init();
    repo.commit_file("seed.txt", "seed\n", "root");
    repo.write_file("a.txt", "content\n");
    repo.git(&["add", "--", "a.txt"]);
    set_up(&mut repo);
    let (exec, cancel) = env();
    let repo_info = info(&repo).await;
    let err = commit::commit(
        &exec,
        &repo_info,
        "feat: something the outside will not have",
        CommitOptions::default(),
        unheld(),
        &cancel,
    )
    .await
    .expect_err("the commit is turned down");
    (repo, err)
}

/// A report: nothing was half written and `--no-verify` stays off, so
/// there is no next move (デザイン規約 §答えの要らない報せ). The screen says
/// who said no; the hook's words — both streams, as git sends a commit
/// hook's stdout to its stderr — are the log's.
#[tokio::test]
async fn a_commit_a_hook_declines_is_reported_as_the_hooks() {
    let (mut repo, err) = refused_commit(|repo| {
        repo.write_hook(
            "pre-commit",
            "echo \"a.txt:1 trailing whitespace\"\necho \"lint found 1 problem\" >&2\nexit 1\n",
        );
    })
    .await;

    let Some(report) = err.report() else {
        panic!("a commit a hook refused is a report, not a failure of ours: {err}");
    };
    assert_eq!(report.kind, ReportKind::CommitHook, "{err}");
    assert!(
        report.remote.is_empty() && report.name.is_empty() && report.fact.is_empty(),
        "nothing over a network, no ref, no words: {report:?}"
    );
    assert_eq!(
        repo.git(&["log", "-1", "--format=%s"]),
        "root",
        "the commit was not made"
    );
    let said = err.to_string();
    assert!(
        said.contains("git commit")
            && said.contains("lint found 1 problem")
            && said.contains("a.txt:1 trailing whitespace"),
        "the hook's words, both streams, are there for the log: {said}"
    );
}

/// A hook that says nothing, the `commit-msg` hook, and 2.55's warning and
/// hints for `core.commentChar=auto` ahead of the hook's words: each is the
/// hook's no all the same.
#[tokio::test]
async fn a_hook_is_told_apart_from_whatever_git_says_around_it() {
    let (_, silent) = refused_commit(|repo| repo.write_hook("pre-commit", "exit 1\n")).await;
    assert_eq!(
        silent.report().map(|report| report.kind),
        Some(ReportKind::CommitHook),
        "a silent hook: {silent}"
    );
    let (_, message) = refused_commit(|repo| {
        repo.write_hook("commit-msg", "echo \"subject too long\" >&2\nexit 1\n");
    })
    .await;
    assert_eq!(
        message.report().map(|report| report.kind),
        Some(ReportKind::CommitHook),
        "commit-msg: {message}"
    );
    let (_, auto) = refused_commit(|repo| {
        repo.git(&["config", "core.commentChar", "auto"]);
        repo.write_hook("pre-commit", "echo \"lint found 1 problem\" >&2\nexit 1\n");
    })
    .await;
    assert_eq!(
        auto.report().map(|report| report.kind),
        Some(ReportKind::CommitHook),
        "commentChar=auto: {auto}"
    );
}

/// Another git holding the index's lock.
#[tokio::test]
async fn a_commit_another_git_holds_the_index_for_is_reported_as_locked() {
    let (_, err) = refused_commit(|repo| {
        std::fs::write(repo.path.join(".git/index.lock"), "").expect("lock");
    })
    .await;
    assert_eq!(
        err.report().map(|report| report.kind),
        Some(ReportKind::CommitLocked),
        "{err}"
    );
}

/// A key that is not there, and ssh signing with no key named: git cannot
/// sign, and nothing was made.
#[tokio::test]
async fn a_commit_git_could_not_sign_is_reported_as_unsigned() {
    let (mut repo, missing) = refused_commit(|repo| {
        repo.git(&["config", "commit.gpgsign", "true"]);
        repo.git(&["config", "gpg.format", "ssh"]);
        let key = repo.path.join("no-such-key.pub");
        repo.git(&["config", "user.signingkey", &key.to_string_lossy()]);
    })
    .await;
    assert_eq!(
        missing.report().map(|report| report.kind),
        Some(ReportKind::CommitUnsigned),
        "a key that is not there: {missing}"
    );
    assert_eq!(repo.git(&["log", "-1", "--format=%s"]), "root");

    let (_, unnamed) = refused_commit(|repo| {
        repo.git(&["config", "commit.gpgsign", "true"]);
        repo.git(&["config", "gpg.format", "ssh"]);
    })
    .await;
    assert_eq!(
        unnamed.report().map(|report| report.kind),
        Some(ReportKind::CommitUnsigned),
        "no key named: {unnamed}"
    );
}

/// A report: nothing moved, and the box the name was typed into stays open
/// for the answer (デザイン規約 §答えの要らない報せ). A name taken since the
/// press is the one the box could not have answered.
#[tokio::test]
async fn a_rename_to_a_name_that_is_taken_is_reported_under_the_old_name() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.git(&["branch", "taken"]);
    let (exec, cancel) = env();

    let err = branch::rename(&exec, &repo.path, "main", "taken", false, &cancel)
        .await
        .expect_err("git will not take a name that is already there");
    let Some(report) = err.report() else {
        panic!("a name git would not take is a report, not a failure of ours: {err}");
    };
    assert_eq!(report.kind, ReportKind::RenameRefused);
    assert_eq!(report.name, "main", "the row still carries the old name");
    assert_eq!(
        report.fact, "",
        "git's words are not the screen's: its line points to the log"
    );
    assert!(
        err.to_string().contains("git branch") && err.to_string().contains("already exists"),
        "git's whole message is still there for the log: {err}"
    );
    assert_eq!(
        repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]),
        "main",
        "nothing moved"
    );
}

/// git moves the ref before it carries the branch's config section over,
/// so a config another git holds stops it half way: the branch has its new
/// name and the old one is gone. That is not "not renamed", whatever lock
/// the message names.
#[tokio::test]
async fn a_rename_stopped_after_the_ref_moved_is_reported_unfinished() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    std::fs::write(repo.path.join(".git/config.lock"), "").expect("lock");
    let (exec, cancel) = env();

    let err = branch::rename(&exec, &repo.path, "main", "renamed", false, &cancel)
        .await
        .expect_err("git stops when it cannot write the config");
    std::fs::remove_file(repo.path.join(".git/config.lock")).expect("unlock");
    let Some(report) = err.report() else {
        panic!("a rename git stopped half way is a report: {err}");
    };
    assert_eq!(report.kind, ReportKind::RenameUnfinished, "{err}");
    assert_eq!(report.name, "renamed", "the row now carries the new name");
    assert_eq!(report.fact, "", "the screen says it in its own words");
    assert_eq!(
        repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]),
        "renamed",
        "the ref moved before git stopped"
    );
}

/// Another git holding the new name's lock — at that moment, or one that
/// crashed and left the file — is its own report, which says so.
#[tokio::test]
async fn a_rename_another_git_holds_the_lock_for_is_reported_as_locked() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    std::fs::write(repo.path.join(".git/refs/heads/held.lock"), "").expect("lock");
    let (exec, cancel) = env();

    let err = branch::rename(&exec, &repo.path, "main", "held", false, &cancel)
        .await
        .expect_err("git will not write a ref another process has locked");
    let Some(report) = err.report() else {
        panic!("a lock is a report, not a failure of ours: {err}");
    };
    assert_eq!(report.kind, ReportKind::RenameLocked, "{err}");
    assert_eq!(report.fact, "", "the screen says it in its own words");
    assert_eq!(
        repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]),
        "main",
        "nothing moved"
    );
}

/// What an amend does to HEAD is git's, behind the fixed `--amend` the
/// tests above already pass — so the full gate runs it
/// (`-- --ignored ::periodic::`), not every change.
mod periodic {
    use super::*;

    #[tokio::test]
    #[ignore = "what git writes behind a fixed --amend: not worth the pre-merge run"]
    async fn amend_replaces_the_head_commit() {
        let mut repo = TestRepo::init();
        let first = repo.commit_file_id("a.txt", "one\n", "original subject");
        repo.write_file("b.txt", "two\n");
        repo.git(&["add", "--", "b.txt"]);
        let (exec, cancel) = env();
        let repo_info = info(&repo).await;

        commit::commit(
            &exec,
            &repo_info,
            "reworded subject",
            CommitOptions {
                amend: true,
                ..Default::default()
            },
            unheld(),
            &cancel,
        )
        .await
        .expect("amend");

        assert_ne!(
            repo.git(&["rev-parse", "HEAD"]),
            first,
            "amend rewrites the commit"
        );
        assert_eq!(repo.git(&["log", "-1", "--format=%s"]), "reworded subject");
        let files = repo.git(&["show", "--name-only", "--format=", "HEAD"]);
        assert!(files.contains("a.txt") && files.contains("b.txt"));
        assert_eq!(repo.git(&["rev-list", "--count", "HEAD"]), "1");
    }

    #[tokio::test]
    #[ignore = "git's own nothing-to-commit wording behind a fixed commit line: not worth the pre-merge run"]
    async fn committing_nothing_surfaces_gits_own_message() {
        let mut repo = TestRepo::init();
        repo.commit_file("a.txt", "one\n", "root");
        let (exec, cancel) = env();
        let repo_info = info(&repo).await;

        let err = commit::commit(
            &exec,
            &repo_info,
            "nothing here",
            CommitOptions::default(),
            unheld(),
            &cancel,
        )
        .await
        .expect_err("nothing staged");
        assert!(
            err.to_string().contains("nothing to commit"),
            "git's wording is passed through: {err}"
        );
    }
}

/// `reworded` after the amend, a commit made on top before anyone read HEAD:
/// the commit the amend made, not HEAD.
#[tokio::test]
async fn the_reworded_commit_is_found_under_a_commit_made_on_top_after_it() {
    let mut repo = TestRepo::init();
    repo.commit_file("seed.txt", "seed\n", "root");
    let from = repo.commit_file_id("a.txt", "a\n", "old words");
    repo.git(&["commit", "--amend", "--quiet", "-m", "new words"]);
    let made = repo.git(&["rev-parse", "HEAD"]);
    repo.commit_file("b.txt", "b\n", "on top");
    let (exec, cancel) = env();

    let found = commit::reworded(&exec, &repo.path, &oid(&from), "HEAD", &cancel)
        .await
        .expect("read");
    assert_eq!(found.map(|found| found.to_hex()), Some(made));
}

/// The branch put back on the commit the reword replaced holds no reworded
/// commit: nothing to land on, and not the old one.
#[tokio::test]
async fn a_branch_put_back_on_the_old_commit_holds_no_reworded_one() {
    let mut repo = TestRepo::init();
    repo.commit_file("seed.txt", "seed\n", "root");
    let from = repo.commit_file_id("a.txt", "a\n", "old words");
    repo.git(&["commit", "--amend", "--quiet", "-m", "new words"]);
    repo.git(&["reset", "--quiet", "--hard", &from]);
    let (exec, cancel) = env();

    let found = commit::reworded(&exec, &repo.path, &oid(&from), "HEAD", &cancel)
        .await
        .expect("read");
    assert_eq!(found, None);
}

/// A root commit has no parents to stop at: the root of the line is it.
#[tokio::test]
async fn a_reworded_root_is_the_root_of_the_line() {
    let mut repo = TestRepo::init();
    let from = repo.commit_file_id("seed.txt", "seed\n", "old words");
    repo.git(&["commit", "--amend", "--quiet", "-m", "new words"]);
    let made = repo.git(&["rev-parse", "HEAD"]);
    repo.commit_file("b.txt", "b\n", "on top");
    let (exec, cancel) = env();

    let found = commit::reworded(&exec, &repo.path, &oid(&from), "HEAD", &cancel)
        .await
        .expect("read");
    assert_eq!(found.map(|found| found.to_hex()), Some(made));
}

/// The amend git ran rewrote the tip the caller read — with reflogs off
/// too, where the amend's own line begins the log.
#[tokio::test]
async fn a_checked_amend_of_the_tip_it_read_is_the_one_meant() {
    for reflogs in ["true", "false"] {
        let mut repo = TestRepo::init();
        repo.git(&["config", "core.logAllRefUpdates", reflogs]);
        repo.commit_file("seed.txt", "seed\n", "root");
        let meant = repo.commit_file_id("a.txt", "a\n", "old words");
        let (exec, cancel) = env();
        let repo_info = info(&repo).await;

        let amended = commit::amend_checked(
            &exec,
            &repo_info,
            &oid(&meant),
            "refs/heads/main",
            "new words\n",
            unheld(),
            &cancel,
        )
        .await
        .expect("amend");
        assert_eq!(amended, commit::Amended::Meant, "reflogs={reflogs}");
        assert_eq!(repo.git(&["log", "-1", "--format=%s"]), "new words");
        assert_eq!(repo.git(&["rev-list", "--count", "HEAD"]), "2");
    }
}

/// A commit landed between the caller's read of the tip and git's own:
/// the amend took it, and it is put back as it was, the commit meant under
/// it untouched, for the caller to reword that one as a replay.
#[tokio::test]
async fn a_checked_amend_that_took_a_commit_landed_since_the_read_puts_it_back() {
    let mut repo = TestRepo::init();
    repo.commit_file("seed.txt", "seed\n", "root");
    let meant = repo.commit_file_id("a.txt", "a\n", "old words");
    let landed = repo.commit_file_id("b.txt", "b\n", "landed since");
    let (exec, cancel) = env();
    let repo_info = info(&repo).await;

    let amended = commit::amend_checked(
        &exec,
        &repo_info,
        &oid(&meant),
        "refs/heads/main",
        "new words\n",
        unheld(),
        &cancel,
    )
    .await
    .expect("amend");
    assert_eq!(amended, commit::Amended::PutBack);
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), landed);
    assert_eq!(repo.git(&["rev-parse", "HEAD~1"]), meant);
    assert_eq!(repo.git(&["log", "-1", "--format=%s"]), "landed since");
}

/// Reflogs off, the commit that landed in between made with none: the
/// amend writes its own line all the same, and what that line replaced is
/// read from it — the same put back.
#[tokio::test]
async fn a_checked_amend_puts_back_with_reflogs_off_too() {
    let mut repo = TestRepo::init();
    repo.git(&["config", "core.logAllRefUpdates", "false"]);
    repo.commit_file("seed.txt", "seed\n", "root");
    let meant = repo.commit_file_id("a.txt", "a\n", "old words");
    let landed = repo.commit_file_id("b.txt", "b\n", "landed since");
    let (exec, cancel) = env();
    let repo_info = info(&repo).await;

    let amended = commit::amend_checked(
        &exec,
        &repo_info,
        &oid(&meant),
        "refs/heads/main",
        "new words\n",
        unheld(),
        &cancel,
    )
    .await
    .expect("amend");
    assert_eq!(amended, commit::Amended::PutBack);
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), landed);
    assert_eq!(repo.git(&["log", "-1", "--format=%s"]), "landed since");
}

/// The amend's reflog line is git's wording of the subject, not the
/// message given: whitespace folded (2.55 writes `Fix two spaces` for
/// `Fix  two\tspaces`), or rewritten by a `commit-msg` hook. Either way the
/// commit that landed in between is put back, not left rewritten.
#[tokio::test]
async fn a_checked_amend_puts_back_whatever_git_made_of_the_subject() {
    for hook in [false, true] {
        let mut repo = TestRepo::init();
        repo.commit_file("seed.txt", "seed\n", "root");
        let meant = repo.commit_file_id("a.txt", "a\n", "old words");
        let landed = repo.commit_file_id("b.txt", "b\n", "landed since");
        if hook {
            repo.write_hook("commit-msg", "echo 'the hook words it' > \"$1\"\n");
        }
        let (exec, cancel) = env();
        let repo_info = info(&repo).await;

        let amended = commit::amend_checked(
            &exec,
            &repo_info,
            &oid(&meant),
            "refs/heads/main",
            "Fix  two\tspaces\n",
            unheld(),
            &cancel,
        )
        .await
        .unwrap_or_else(|error| panic!("amend, hook={hook}: {error}"));
        assert_eq!(amended, commit::Amended::PutBack, "hook={hook}");
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), landed, "hook={hook}");
        assert_eq!(repo.git(&["rev-parse", "HEAD~1"]), meant, "hook={hook}");
    }
}

/// A `post-commit` hook that amends again — a trailer added, the subject
/// kept — writes its line above the amend's: what the amend replaced is
/// read off the amend's own line, the one above the tip the caller read,
/// so the hook's amend stays.
#[tokio::test]
async fn a_checked_amend_amended_again_by_a_hook_is_the_one_meant() {
    let mut repo = TestRepo::init();
    repo.commit_file("seed.txt", "seed\n", "root");
    let meant = repo.commit_file_id("a.txt", "a\n", "old words");
    repo.write_hook(
        "post-commit",
        "if [ -e .git/amended-again ]; then exit 0; fi\n\
         touch .git/amended-again\n\
         git commit --quiet --amend -m 'new words' -m 'Signed-off-by: a hook'\n",
    );
    let (exec, cancel) = env();
    let repo_info = info(&repo).await;

    let amended = commit::amend_checked(
        &exec,
        &repo_info,
        &oid(&meant),
        "refs/heads/main",
        "new words\n",
        unheld(),
        &cancel,
    )
    .await
    .expect("amend");
    assert_eq!(amended, commit::Amended::Meant);
    assert_eq!(repo.git(&["log", "--format=%s"]), "new words\nroot");
    assert_eq!(
        repo.git(&["log", "-1", "--format=%b"]),
        "Signed-off-by: a hook",
        "the hook's amend is the tip"
    );
}
