//! Commit details and file diffs against real git.

// Test scaffolding may panic; `allow-*-in-tests` only covers `#[test]` fns.
#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use crate::support::TestRepo;
use crate::support::exec::{env, isolated, logged};
use crate::support::stage::file_diff;
use platitude_core::Oid;
use platitude_core::details::{self, DiffTarget};
use platitude_core::parse::diff::DiffLineKind;
use platitude_core::process::GitCommand;
use tokio_util::sync::CancellationToken;

#[tokio::test]
async fn details_of_a_merge_commit_use_the_first_parent() {
    let mut repo = TestRepo::init();
    repo.commit_file("base.txt", "base\n", "root");
    repo.git(&["checkout", "-b", "side"]);
    repo.commit_file("side.txt", "side\n", "side work");
    repo.git(&["checkout", "main"]);
    repo.commit_file("main.txt", "main\n", "main work");
    repo.git(&[
        "merge",
        "--no-ff",
        "-m",
        "merge side\n\nbody of merge 日本語",
        "side",
    ]);
    let merge_sha = repo.git(&["rev-parse", "HEAD"]);
    let main_sha = repo.git(&["rev-parse", "HEAD^1"]);

    let (executor, cancel) = env();
    let oid = Oid::from_hex_str(&merge_sha).unwrap();
    let d = details::commit_details(&executor, &repo.path, &oid, &cancel)
        .await
        .unwrap();

    assert_eq!(d.oid, oid);
    assert_eq!(d.parents.len(), 2);
    assert_eq!(d.parents[0], Oid::from_hex_str(&main_sha).unwrap());
    assert_eq!(d.author_name, "Test User");
    assert_eq!(d.message, "merge side\n\nbody of merge 日本語");
    // First-parent diff of the merge = what the merge brought in: side.txt.
    let paths: Vec<&str> = d.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, vec!["side.txt"]);
    assert_eq!(d.files[0].status, 'A');
}

#[tokio::test]
async fn details_of_the_root_commit_show_created_files() {
    let mut repo = TestRepo::init();
    let root = repo.commit_file_id("first.txt", "hello\n", "root commit");

    let (executor, cancel) = env();
    let oid = Oid::from_hex_str(&root).unwrap();
    let d = details::commit_details(&executor, &repo.path, &oid, &cancel)
        .await
        .unwrap();
    assert!(d.parents.is_empty());
    assert_eq!(d.files.len(), 1);
    assert_eq!(d.files[0].status, 'A');
    assert_eq!(d.files[0].path, "first.txt");
}

#[tokio::test]
async fn details_read_co_authors_whatever_case_the_trailer_used() {
    let mut repo = TestRepo::init();
    // Tools write `Co-Authored-By`, the convention `Co-authored-by`; git's
    // `key=` matches both. The one in the prose stays out: git decides the
    // final trailer block, and a hand scan would break the count below.
    let sha = repo.commit_file_id(
        "a.txt",
        "one\n",
        "feat: two hands on it\n\nI wrote Co-authored-by: nobody <n@e.com> in the body\n\n\
         Co-Authored-By: Claude Opus 5 <noreply@anthropic.com>\n\
         co-authored-by: Bob Builder <bob@example.com>",
    );

    let (executor, cancel) = env();
    let oid = Oid::from_hex_str(&sha).unwrap();
    let d = details::commit_details(&executor, &repo.path, &oid, &cancel)
        .await
        .unwrap();

    assert_eq!(d.co_authors.len(), 2);
    assert_eq!(d.co_authors[0].name, "Claude Opus 5");
    assert_eq!(d.co_authors[0].email, "noreply@anthropic.com");
    assert_eq!(d.co_authors[1].name, "Bob Builder");
    assert_eq!(d.co_authors[1].email, "bob@example.com");
    // The trailer stays in the message: the description box edits what
    // gets saved.
    assert!(d.message.contains("Co-Authored-By: Claude Opus 5"));
}

/// A message kept as written (`--cleanup=verbatim`) reads back with its
/// own blank lines at the end: only the last line's ending goes, as `%B`
/// writes the message and then the `-z` NUL with nothing between.
#[tokio::test]
async fn details_keep_the_blank_lines_a_message_ends_with() {
    let mut repo = TestRepo::init();
    repo.git(&[
        "commit",
        "--allow-empty",
        "--cleanup=verbatim",
        "-m",
        "subject\n\n  body\n\n\n",
    ]);
    let sha = repo.git(&["rev-parse", "HEAD"]);

    let (executor, cancel) = env();
    let oid = Oid::from_hex_str(sha.trim()).unwrap();
    let d = details::commit_details(&executor, &repo.path, &oid, &cancel)
        .await
        .unwrap();

    assert_eq!(d.message, "subject\n\n  body\n\n");
}

/// The editor's count (`trailers::co_authors_in`, a copy of git's rule so
/// it costs no process per keystroke) credits whoever git records for the
/// same body: each body is committed under a subject and git's own
/// trailer read is the answer.
#[test]
fn a_typed_body_credits_whoever_git_records() {
    let mut repo = TestRepo::init();
    let bodies = [
        "Co-authored-by: Bob <b@e.com>",
        "Co-authored-by: A <a@e.com>\nCo-Authored-By: B <b@e.com>",
        "Some prose.\n\nCo-authored-by: Bob <b@e.com>\nSigned-off-by: Al <a@e.com>",
        // A git-generated trailer lets prose share the block, up to 3 lines
        // of it per trailer.
        "Some prose.\n\nPaired today.\nCo-authored-by: Bob <b@e.com>\nSigned-off-by: Al <a@e.com>",
        "Some prose.\n\nPaired today, and on and on.\nMore prose.\nAnd more.\nCo-authored-by: Bob <b@e.com>",
        "I wrote Co-authored-by: nobody <n@e.com> in the body.",
        "Prose.\n\nCo-authored-by : Bob <b@e.com>",
        "Prose.\n\nCo-authored-by: Bob\n  <b@e.com>",
        "Prose.\n\n  indented first\nCo-authored-by: Bob <b@e.com>",
        "Prose.\n\nCo_authored_by: Bob <b@e.com>\nCo-authored-by: Al <a@e.com>",
        "Prose.\n\nCo-authored-by: Bob <b@e.com>\n\n",
        // `commit -m` keeps a `#` line; git's trailer read passes over it.
        "Prose.\n\n# a note\nCo-authored-by: Bob <b@e.com>",
        // …and ends the trailer before it: the indented line after it
        // continues nothing.
        "Prose.\n\nSigned-off-by: Al <a@e.com>\nCo-authored-by: Bob <b@e.com>\n# note\n Carol <c@e.com>",
    ];
    let mut wrong = Vec::new();
    for body in bodies {
        repo.git(&[
            "commit",
            "--allow-empty",
            "-m",
            &format!("subject\n\n{body}"),
        ]);
        let field = repo.git(&[
            "log",
            "-1",
            "--format=%(trailers:key=Co-authored-by,valueonly,separator=%x1f)",
        ]);
        let typed = platitude_core::trailers::co_authors_in(body);
        let recorded = platitude_core::trailers::parse_co_authors(&field);
        if typed != recorded {
            wrong.push(format!("{body:?}: typed {typed:?}, git {recorded:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[tokio::test]
async fn details_report_renames_with_scores() {
    let mut repo = TestRepo::init();
    repo.commit_file("before.txt", "stable content here\n", "add file");
    repo.git(&["mv", "before.txt", "after.txt"]);
    repo.git(&["commit", "-m", "rename it"]);
    let sha = repo.git(&["rev-parse", "HEAD"]);

    let (executor, cancel) = env();
    let oid = Oid::from_hex_str(&sha).unwrap();
    let d = details::commit_details(&executor, &repo.path, &oid, &cancel)
        .await
        .unwrap();
    assert_eq!(d.files.len(), 1);
    let f = &d.files[0];
    assert_eq!(f.status, 'R');
    assert_eq!(f.path, "after.txt");
    assert_eq!(f.orig_path.as_deref(), Some("before.txt"));
    assert_eq!(f.score, Some(100));
}

#[tokio::test]
async fn commit_file_diff_has_hunks_and_line_numbers() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "one\ntwo\nthree\n", "add");
    repo.write_file("f.txt", "one\ntwo changed\nthree\n");
    repo.git(&["commit", "-am", "change line two"]);
    let sha = repo.git(&["rev-parse", "HEAD"]);
    let parent = repo.git(&["rev-parse", "HEAD^"]);

    let (executor, cancel) = env();
    let target = DiffTarget::Commit {
        oid: Oid::from_hex_str(&sha).unwrap(),
        parent: Some(Oid::from_hex_str(&parent).unwrap()),
        path: "f.txt".to_string(),
        orig_path: None,
    };
    let patches = file_diff(&executor, &repo.path, &target, &cancel)
        .await
        .unwrap();
    assert_eq!(patches.len(), 1);
    let patch = &patches[0];
    assert_eq!(patch.path(), "f.txt");
    assert_eq!(patch.hunks.len(), 1);
    let lines = &patch.hunks[0].lines;
    let del = lines
        .iter()
        .find(|l| l.kind == DiffLineKind::Deletion)
        .unwrap();
    assert_eq!(del.text, "two");
    assert_eq!(del.old_no, Some(2));
    let add = lines
        .iter()
        .find(|l| l.kind == DiffLineKind::Addition)
        .unwrap();
    assert_eq!(add.text, "two changed");
    assert_eq!(add.new_no, Some(2));
}

#[tokio::test]
async fn staged_and_unstaged_diffs_are_separate() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "committed\n", "base");
    repo.write_file("f.txt", "staged version\n");
    repo.git(&["add", "--", "f.txt"]);
    repo.write_file("f.txt", "working tree version\n");

    let (executor, cancel) = env();

    let staged = file_diff(
        &executor,
        &repo.path,
        &DiffTarget::Staged {
            path: "f.txt".to_string(),
            orig_path: None,
        },
        &cancel,
    )
    .await
    .unwrap();
    let staged_adds: Vec<&str> = staged[0].hunks[0]
        .lines
        .iter()
        .filter(|l| l.kind == DiffLineKind::Addition)
        .map(|l| l.text.as_str())
        .collect();
    assert_eq!(staged_adds, vec!["staged version"]);

    let unstaged = file_diff(
        &executor,
        &repo.path,
        &DiffTarget::Unstaged {
            path: "f.txt".to_string(),
        },
        &cancel,
    )
    .await
    .unwrap();
    let unstaged_adds: Vec<&str> = unstaged[0].hunks[0]
        .lines
        .iter()
        .filter(|l| l.kind == DiffLineKind::Addition)
        .map(|l| l.text.as_str())
        .collect();
    assert_eq!(unstaged_adds, vec!["working tree version"]);
}

/// A reader's diff configuration does not reach the shape read here: the
/// prefixes the header parser strips (`diff.srcPrefix` / `diff.dstPrefix`
/// are 2.45's, which the minimum ignores) and the context a part needs to
/// apply, where `diff.context=0` would leave a hunk no `git apply` takes.
#[tokio::test]
async fn a_readers_diff_configuration_does_not_reshape_what_is_read() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "1\n2\n3\n4\n5\n6\n7\n", "base");
    repo.git(&["config", "diff.noprefix", "true"]);
    repo.git(&["config", "diff.srcPrefix", "x/"]);
    repo.git(&["config", "diff.dstPrefix", "y/"]);
    repo.git(&["config", "diff.context", "0"]);
    repo.write_file("f.txt", "1\n2\n3\nfour\n5\n6\n7\n");
    let (executor, cancel) = env();

    let files = file_diff(
        &executor,
        &repo.path,
        &DiffTarget::Unstaged {
            path: "f.txt".to_string(),
        },
        &cancel,
    )
    .await
    .unwrap();
    assert_eq!(
        (files[0].old_path.as_deref(), files[0].new_path.as_deref()),
        (Some("f.txt"), Some("f.txt")),
        "the prefixes are the ones the parser strips: {files:?}"
    );
    let context = files[0].hunks[0]
        .lines
        .iter()
        .filter(|l| l.kind == DiffLineKind::Context)
        .count();
    assert_eq!(
        context, 6,
        "three lines of context each side, whatever diff.context says"
    );
}

#[tokio::test]
async fn untracked_file_renders_as_all_additions() {
    let mut repo = TestRepo::init();
    repo.commit_file("base.txt", "x\n", "base");
    repo.write_file("brand new.txt", "line 1\nline 2\n");

    let (executor, cancel) = env();
    let patches = file_diff(
        &executor,
        &repo.path,
        &DiffTarget::Untracked {
            path: "brand new.txt".to_string(),
        },
        &cancel,
    )
    .await
    .unwrap();
    assert_eq!(patches.len(), 1);
    let lines = &patches[0].hunks[0].lines;
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(|l| l.kind == DiffLineKind::Addition));
    assert_eq!(lines[0].text, "line 1");
}

#[tokio::test]
async fn binary_file_diff_is_flagged() {
    let mut repo = TestRepo::init();
    repo.commit_file("t.txt", "x\n", "base");
    std::fs::write(repo.path.join("blob.bin"), [0u8, 159, 146, 150, 0, 1, 2]).unwrap();
    repo.git(&["add", "--", "blob.bin"]);
    repo.git(&["commit", "-m", "add binary"]);
    let sha = repo.git(&["rev-parse", "HEAD"]);
    let parent = repo.git(&["rev-parse", "HEAD^"]);

    let (executor, cancel) = env();
    let patches = file_diff(
        &executor,
        &repo.path,
        &DiffTarget::Commit {
            oid: Oid::from_hex_str(&sha).unwrap(),
            parent: Some(Oid::from_hex_str(&parent).unwrap()),
            path: "blob.bin".to_string(),
            orig_path: None,
        },
        &cancel,
    )
    .await
    .unwrap();
    assert_eq!(patches.len(), 1);
    assert!(patches[0].is_binary);
    assert!(patches[0].hunks.is_empty());
}

/// Stops a merge on `UU`, `AA`, `DU` (we deleted) and `UD` (they deleted)
/// at once. The first two have two blobs and get a combined diff; the
/// other two get a bare `* Unmerged path` line.
fn stopped_merge_of_four_kinds(repo: &mut TestRepo) {
    repo.commit_file("both.txt", "one\ntwo\nthree\n", "base");
    repo.commit_file("ours-del.txt", "base\n", "one we will drop");
    repo.commit_file("theirs-del.txt", "base\n", "one they will drop");

    repo.git(&["checkout", "-b", "side"]);
    repo.write_file("both.txt", "one\nTHEIRS\nthree\n");
    repo.write_file("ours-del.txt", "they keep editing\n");
    repo.write_file("added.txt", "their new file\n");
    std::fs::remove_file(repo.path.join("theirs-del.txt")).unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-m", "the other side of all four"]);

    repo.git(&["checkout", "main"]);
    repo.write_file("both.txt", "one\nOURS\nthree\n");
    repo.write_file("theirs-del.txt", "we keep editing\n");
    repo.write_file("added.txt", "our new file\n");
    std::fs::remove_file(repo.path.join("ours-del.txt")).unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-m", "our side of all four"]);

    repo.git_expect_failure(&["merge", "--no-edit", "side"]);
}

#[tokio::test]
async fn a_stopped_merge_reads_back_all_four_conflict_kinds() {
    let mut repo = TestRepo::init();
    stopped_merge_of_four_kinds(&mut repo);

    let (executor, cancel) = env();

    // UU: the full combined shape, markers and all.
    let patches = file_diff(
        &executor,
        &repo.path,
        &DiffTarget::Unstaged {
            path: "both.txt".to_string(),
        },
        &cancel,
    )
    .await
    .unwrap();
    assert_eq!(patches.len(), 1);
    let patch = &patches[0];
    assert!(patch.is_combined, "a conflicted path has two old sides");
    assert!(!patch.unmerged, "this one does have a patch");
    assert_eq!(patch.path(), "both.txt");
    assert_eq!(patch.hunks.len(), 1);
    let hunk = &patch.hunks[0];
    assert_eq!(
        hunk.extra_old.len(),
        1,
        "one range per parent after the first"
    );

    let markers: Vec<&str> = hunk.lines.iter().map(|l| l.markers.as_str()).collect();
    assert_eq!(
        markers,
        vec!["  ", "++", " +", "++", "+ ", "++", "  "],
        "context, then our side and theirs fenced by the markers git left"
    );
    let text: Vec<&str> = hunk.lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(text[2], "OURS");
    assert_eq!(text[4], "THEIRS");
    assert!(text[1].starts_with("<<<<<<<"));
    assert!(text[3].starts_with("======="));
    assert!(text[5].starts_with(">>>>>>>"));

    // The result's numbering is the file on disk, markers and all.
    let result: Vec<Option<u32>> = hunk.lines.iter().map(|l| l.new_no).collect();
    assert_eq!(
        result,
        vec![
            Some(1),
            Some(2),
            Some(3),
            Some(4),
            Some(5),
            Some(6),
            Some(7)
        ]
    );
    // Our side's numbering skips what only the other side (or neither) has.
    let ours: Vec<Option<u32>> = hunk.lines.iter().map(|l| l.old_no).collect();
    assert_eq!(
        ours,
        vec![Some(1), None, Some(2), None, None, None, Some(3)]
    );

    // AA: combined too, keeping both sides' paths — read as new, it would
    // lose the pane's pieces for the wrong reason.
    let patches = file_diff(
        &executor,
        &repo.path,
        &DiffTarget::Unstaged {
            path: "added.txt".to_string(),
        },
        &cancel,
    )
    .await
    .unwrap();
    let patch = &patches[0];
    assert!(patch.is_combined);
    assert!(patch.old_path.is_some());
    assert!(patch.new_path.is_some());
    assert!(!patch.hunks.is_empty());

    // DU / UD: named but not diffed.
    for path in ["ours-del.txt", "theirs-del.txt"] {
        let patches = file_diff(
            &executor,
            &repo.path,
            &DiffTarget::Unstaged {
                path: path.to_string(),
            },
            &cancel,
        )
        .await
        .unwrap();
        assert_eq!(patches.len(), 1, "{path}");
        assert!(patches[0].unmerged, "{path} is named but not diffed");
        assert!(!patches[0].is_combined, "{path}");
        assert!(patches[0].hunks.is_empty(), "{path}");
        assert_eq!(patches[0].path(), path);
    }
}

// ---------------------------------------------------------------------------
// A choice of several commits (デザイン規約 §複数のコミットを選ぶ)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn a_choice_lists_what_each_of_its_commits_changed() {
    let mut repo = TestRepo::init();
    let older = repo.commit_file_id("a.txt", "a\n", "older chosen");
    repo.commit_file("between.txt", "b\n", "not chosen");
    let newer = repo.commit_file_id("c.txt", "c\n", "newer chosen");

    let (executor, cancel) = env();
    // Newest first, the order the graph hands a choice over in.
    let chosen = [
        Oid::from_hex_str(&newer).unwrap(),
        Oid::from_hex_str(&older).unwrap(),
    ];
    let files = details::union_files(&executor, &repo.path, &chosen, &cancel)
        .await
        .unwrap();
    let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, vec!["c.txt", "a.txt"]);
}

#[tokio::test]
async fn a_path_two_of_the_chosen_touched_is_listed_once_as_the_newest_left_it() {
    let mut repo = TestRepo::init();
    let added = repo.commit_file_id("f.txt", "one\n", "adds it");
    let changed = repo.commit_file_id("f.txt", "two\n", "changes it");

    let (executor, cancel) = env();
    let chosen = [
        Oid::from_hex_str(&changed).unwrap(),
        Oid::from_hex_str(&added).unwrap(),
    ];
    let files = details::union_files(&executor, &repo.path, &chosen, &cancel)
        .await
        .unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "f.txt");
    assert_eq!(files[0].status, 'M');
}

#[tokio::test]
async fn comparing_two_commits_is_not_what_each_of_them_changed() {
    // A comparison carries what the unchosen commit between them did and
    // drops what the older one did itself, the side it is measured from.
    let mut repo = TestRepo::init();
    repo.commit_file("base.txt", "base\n", "root");
    let older = repo.commit_file_id("a.txt", "a\n", "older chosen");
    repo.commit_file("between.txt", "b\n", "not chosen");
    let newer = repo.commit_file_id("c.txt", "c\n", "newer chosen");

    let (executor, cancel) = env();
    let from = Oid::from_hex_str(&older).unwrap();
    let to = Oid::from_hex_str(&newer).unwrap();

    let compared = details::compare_files(&executor, &repo.path, &from, &to, &cancel)
        .await
        .unwrap();
    let paths: Vec<&str> = compared.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, vec!["between.txt", "c.txt"]);

    let union = details::union_files(&executor, &repo.path, &[to, from], &cancel)
        .await
        .unwrap();
    let paths: Vec<&str> = union.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, vec!["c.txt", "a.txt"]);
}

#[tokio::test]
async fn a_choice_stacks_the_patch_of_each_commit_that_touched_the_file() {
    let mut repo = TestRepo::init();
    let older = repo.commit_file_id("f.txt", "one\n", "older chosen");
    repo.commit_file("f.txt", "two\n", "not chosen");
    let newer = repo.commit_file_id("f.txt", "three\n", "newer chosen");

    let (executor, cancel) = env();
    let patches = file_diff(
        &executor,
        &repo.path,
        &DiffTarget::Choice {
            oids: vec![
                Oid::from_hex_str(&newer).unwrap(),
                Oid::from_hex_str(&older).unwrap(),
            ],
            path: "f.txt".to_string(),
            orig_path: None,
        },
        &cancel,
    )
    .await
    .unwrap();

    // Oldest first, as a cherry-pick would apply them. Each names its
    // commit by its whole id, or the second reads as more of the first.
    assert_eq!(patches.len(), 2);
    assert_eq!(patches[0].from_commit, format!("{older} older chosen"));
    assert_eq!(patches[1].from_commit, format!("{newer} newer chosen"));

    let lines = |i: usize| -> Vec<(DiffLineKind, String)> {
        patches[i].hunks[0]
            .lines
            .iter()
            .map(|l| (l.kind, l.text.clone()))
            .collect()
    };
    assert_eq!(lines(0), vec![(DiffLineKind::Addition, "one".to_string())]);
    // The unchosen commit's own line shows only where the chosen
    // commit took it away.
    assert_eq!(
        lines(1),
        vec![
            (DiffLineKind::Deletion, "two".to_string()),
            (DiffLineKind::Addition, "three".to_string())
        ]
    );
}

/// Commits enough for their ids not to fit a Windows command line (32,767
/// characters). One Shift click chooses as many.
const PAST_A_COMMAND_LINE: usize = 1_000;

/// A line of that many commits, newest first: each writes `f.txt` anew and
/// adds a file of its own.
async fn more_than_a_command_line_names(repo: &mut TestRepo) -> Vec<Oid> {
    let mut stream = String::new();
    for at in 0..PAST_A_COMMAND_LINE {
        stream.push_str(&format!(
            "commit refs/heads/main\ncommitter t <t@example.invalid> {} +0000\ndata 1\nc\n\
             M 100644 inline f.txt\ndata 5\n{at:04}\n\nM 100644 inline n{at:04}.txt\ndata 0\n\n",
            1_700_000_000 + at,
        ));
    }
    let import = GitCommand::new()
        .cwd(&repo.path)
        .args(["fast-import", "--quiet"])
        .input(stream.into_bytes());
    isolated()
        .run(import, &CancellationToken::new())
        .await
        .expect("the line of commits");
    let chosen: Vec<Oid> = repo
        .git(&["rev-list", "main", "--"])
        .lines()
        .map(|hex| Oid::from_hex_str(hex).expect("a commit"))
        .collect();
    assert_eq!(chosen.len(), PAST_A_COMMAND_LINE);
    chosen
}

#[tokio::test]
async fn one_git_lists_a_choice_a_command_line_has_no_room_for() {
    let mut repo = TestRepo::init();
    let chosen = more_than_a_command_line_names(&mut repo).await;

    let (executor, log, cancel) = logged();
    let files = details::union_files(&executor, &repo.path, &chosen, &cancel)
        .await
        .unwrap();

    assert_eq!(
        files.len(),
        PAST_A_COMMAND_LINE + 1,
        "each commit's and f.txt"
    );
    let newest: Vec<&str> = files[..3].iter().map(|f| f.path.as_str()).collect();
    assert_eq!(newest, ["f.txt", "n0999.txt", "n0998.txt"]);
    assert_eq!(files.last().map(|f| f.path.as_str()), Some("n0000.txt"));
    let asked = log.displays();
    assert_eq!(asked.len(), 1, "{asked:?}");
}

#[tokio::test]
async fn a_file_of_a_choice_a_command_line_has_no_room_for_shows_each_patch() {
    let mut repo = TestRepo::init();
    let chosen = more_than_a_command_line_names(&mut repo).await;

    let (executor, cancel) = env();
    let patches = file_diff(
        &executor,
        &repo.path,
        &DiffTarget::Choice {
            oids: chosen.clone(),
            path: "f.txt".to_string(),
            orig_path: None,
        },
        &cancel,
    )
    .await
    .expect("git started");

    let heads: Vec<&str> = patches.iter().map(|p| p.from_commit.as_str()).collect();
    let oldest_first: Vec<String> = chosen.iter().rev().map(|oid| format!("{oid} c")).collect();
    assert_eq!(heads, oldest_first);
}

#[tokio::test]
async fn a_diff_of_one_thing_names_no_commit_above_it() {
    let mut repo = TestRepo::init();
    let sha = repo.commit_file_id("f.txt", "one\n", "root");

    let (executor, cancel) = env();
    let patches = file_diff(
        &executor,
        &repo.path,
        &DiffTarget::Commit {
            oid: Oid::from_hex_str(&sha).unwrap(),
            parent: None,
            path: "f.txt".to_string(),
            orig_path: None,
        },
        &cancel,
    )
    .await
    .unwrap();
    // The band is for a stack; a lone patch already has the pane's heading.
    assert_eq!(patches.len(), 1);
    assert!(patches[0].from_commit.is_empty());
}

#[tokio::test]
async fn the_patch_behind_a_compared_row_is_between_the_two_commits() {
    let mut repo = TestRepo::init();
    let from = repo.commit_file_id("f.txt", "one\n", "first");
    repo.commit_file("f.txt", "two\n", "between");
    let to = repo.commit_file_id("f.txt", "three\n", "last");

    let (executor, cancel) = env();
    let patches = file_diff(
        &executor,
        &repo.path,
        &DiffTarget::Range {
            from: Oid::from_hex_str(&from).unwrap(),
            to: Oid::from_hex_str(&to).unwrap(),
            path: "f.txt".to_string(),
            orig_path: None,
        },
        &cancel,
    )
    .await
    .unwrap();
    assert_eq!(patches.len(), 1);
    assert_eq!(patches[0].path(), "f.txt");
    let lines: Vec<(DiffLineKind, &str)> = patches[0].hunks[0]
        .lines
        .iter()
        .map(|l| (l.kind, l.text.as_str()))
        .collect();
    // Both ends, and nothing of the commit standing between them.
    assert_eq!(
        lines,
        vec![
            (DiffLineKind::Deletion, "one"),
            (DiffLineKind::Addition, "three")
        ]
    );
}

/// That `git show` still writes the two record shapes `details::tests` reads
/// from hand-written bytes (`a_commit_that_changed_nothing_ends_at_the_record`,
/// `a_message_that_reads_like_a_status_line_stays_in_the_message`), which
/// moves only with git — so the full gate (`-- --ignored ::periodic::`)
/// runs these, not every change.
mod periodic {
    use super::*;

    #[tokio::test]
    #[ignore = "the record git show stops at for a commit that changed nothing: not worth the pre-merge run"]
    async fn details_of_a_commit_that_changed_nothing_list_no_files() {
        let mut repo = TestRepo::init();
        repo.commit_file("a.txt", "one\n", "add file");
        repo.git(&["commit", "--allow-empty", "-m", "nothing to see"]);
        let sha = repo.git(&["rev-parse", "HEAD"]);

        let (executor, cancel) = env();
        let oid = Oid::from_hex_str(&sha).unwrap();
        let d = details::commit_details(&executor, &repo.path, &oid, &cancel)
            .await
            .unwrap();
        // The one input where git stops after the record: no file list, and
        // no newline before it.
        assert_eq!(d.message, "nothing to see");
        assert!(d.files.is_empty(), "got {:?}", d.files);
    }

    #[tokio::test]
    #[ignore = "git show's NUL between a message and its files: not worth the pre-merge run"]
    async fn a_message_that_reads_like_a_file_list_is_not_read_as_one() {
        let mut repo = TestRepo::init();
        // Metadata and files arrive from one `git show`, so only the NUL
        // count may split them; a message can describe its diff in prose.
        let sha = repo.commit_file_id(
            "real.txt",
            "one\n",
            "docs: explain the notation\n\nA\tinvented/one.txt\nM\tinvented/two.txt",
        );

        let (executor, cancel) = env();
        let oid = Oid::from_hex_str(&sha).unwrap();
        let d = details::commit_details(&executor, &repo.path, &oid, &cancel)
            .await
            .unwrap();
        assert!(d.message.contains("A\tinvented/one.txt"));
        let paths: Vec<&str> = d.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, vec!["real.txt"]);
    }
}
