//! Tests of [`crate::sequencer`]'s todo rendering and helpers, in a
//! file of their own (structure.md §分割).

use std::path::{Path, PathBuf};

use super::{plan::has_parent_header, run::sh_quote, todo::parse_todo};
use crate::sequencer::*;

#[test]
fn renders_the_actions_git_understands() {
    let lines = vec![
        TodoLine::Command {
            action: TodoAction::Pick,
            oid: "aaa".into(),
            subject: "first".into(),
        },
        TodoLine::Command {
            action: TodoAction::Fixup,
            oid: "bbb".into(),
            subject: "second".into(),
        },
        TodoLine::Exec {
            command: "git commit --amend".into(),
        },
    ];
    assert_eq!(
        render_todo(&lines),
        "pick aaa first\nfixup bbb second\nexec git commit --amend\n"
    );
}

#[test]
fn reword_renders_as_pick_because_the_exec_carries_the_message() {
    let lines = vec![TodoLine::Command {
        action: TodoAction::Reword,
        oid: "aaa".into(),
        subject: "s".into(),
    }];
    assert_eq!(render_todo(&lines), "pick aaa s\n");
}

#[test]
fn newlines_in_a_subject_cannot_forge_commands() {
    let lines = vec![TodoLine::Command {
        action: TodoAction::Pick,
        oid: "aaa".into(),
        subject: "innocent\ndrop bbb".into(),
    }];
    assert_eq!(render_todo(&lines), "pick aaa innocent drop bbb\n");
}

#[test]
fn parses_git_own_todo_including_short_forms() {
    let text = "\
# This is a combination of 2 commits.
pick 1111111 first subject
f 2222222 second subject

x echo hi
drop 3333333 gone
noop-command 4444444 ignored
";
    let lines = parse_todo(text);
    assert_eq!(lines.len(), 4);
    assert_eq!(
        lines[0],
        TodoLine::Command {
            action: TodoAction::Pick,
            oid: "1111111".into(),
            subject: "first subject".into()
        }
    );
    assert_eq!(
        lines[1],
        TodoLine::Command {
            action: TodoAction::Fixup,
            oid: "2222222".into(),
            subject: "second subject".into()
        }
    );
    assert_eq!(
        lines[2],
        TodoLine::Exec {
            command: "echo hi".into()
        }
    );
    assert_eq!(
        lines[3],
        TodoLine::Command {
            action: TodoAction::Drop,
            oid: "3333333".into(),
            subject: "gone".into()
        }
    );
}

#[test]
fn render_and_parse_round_trip() {
    let lines = parse_todo("pick aaa one\nsquash bbb two\n");
    assert_eq!(render_todo(&lines), "pick aaa one\nsquash bbb two\n");
}

/// Real `--update-refs` todo (git 2.51): one line per local branch inside
/// the range, none for the tag, and a comment where another worktree
/// has the branch checked out.
const GENERATED: &str = "\
pick 987d296 # c2
update-ref refs/heads/inside-a

pick 87156cc # c3
# Ref refs/heads/held checked out at 'C:/tmp/ur-held'

pick 5e34748 # c4
update-ref refs/heads/inside-b

pick 3c37418 # c5

# Rebase d9df930..3c37418 onto d9df930 (6 commands)
# Commands:
# p, pick <commit> = use commit
";

fn full(short: &str) -> String {
    format!("{short}{}", "0".repeat(40 - short.len()))
}

/// Writing the plan whole instead would move no ref under a person's own
/// `rebase.updateRefs`.
#[test]
fn the_plan_carries_over_the_ref_lines_git_wrote() {
    let plan = format!(
        "pick {} c2\nreword {} c3\nexec git commit --amend --file m\npick {} c4\npick {} c5\n",
        full("987d296"),
        full("87156cc"),
        full("5e34748"),
        full("3c37418")
    );
    let merged = merge_todo(&plan, GENERATED);
    assert_eq!(
        merged.text,
        format!(
            "pick {} c2\nupdate-ref refs/heads/inside-a\nreword {} c3\n\
             exec git commit --amend --file m\npick {} c4\nupdate-ref refs/heads/inside-b\n\
             pick {} c5\n",
            full("987d296"),
            full("87156cc"),
            full("5e34748"),
            full("3c37418")
        ),
        "each ref line follows the commit git wrote it after — and a reword's own \
         exec comes first, since that is what leaves HEAD where the ref lands"
    );
    assert!(merged.strays.is_empty());
    assert!(
        !merged.text.contains("checked out at"),
        "the comment goes: git reads none of them, and the branch it names is one \
         git deliberately gave no ref line"
    );
}

/// A dropped row keeps its ref line too, so the branch lands where that
/// commit used to be.
#[test]
fn a_ref_line_travels_with_the_commit_it_was_written_after() {
    let plan = format!(
        "pick {} c4\npick {} c2\ndrop {} c3\npick {} c5\n",
        full("5e34748"),
        full("987d296"),
        full("87156cc"),
        full("3c37418")
    );
    let merged = merge_todo(&plan, GENERATED);
    let lines: Vec<&str> = merged.text.lines().collect();
    assert_eq!(lines[1], "update-ref refs/heads/inside-b");
    assert_eq!(lines[3], "update-ref refs/heads/inside-a");
    assert_eq!(lines.len(), 6, "and nothing else was added: {lines:?}");
}

/// The range moved between the plan and the spawn: git's commits the plan
/// does not name are told, as git wrote them, for the helper to install
/// nothing over them (`apply_plan`).
#[test]
fn a_commit_the_plan_does_not_name_is_told_as_git_wrote_it() {
    let plan = format!("pick {} c2\npick {} c5\n", full("987d296"), full("3c37418"));
    let merged = merge_todo(&plan, GENERATED);
    assert_eq!(
        merged.strays,
        vec!["pick 87156cc # c3", "pick 5e34748 # c4"]
    );
}

#[cfg(windows)]
#[test]
fn editor_command_is_shell_quoted_with_forward_slashes() {
    let cmd = sequence_editor_command(Path::new(r"C:\Program Files\pg\platitude-gg.exe"));
    assert_eq!(cmd, "'C:/Program Files/pg/platitude-gg.exe' --todo-editor");
}

#[cfg(not(windows))]
#[test]
fn editor_command_keeps_a_backslash_in_a_folders_name() {
    let cmd = sequence_editor_command(Path::new(r"/opt/we\ird dir/helper"));
    assert_eq!(cmd, r"'/opt/we\ird dir/helper' --todo-editor");
}

#[test]
fn single_quotes_in_a_path_are_escaped() {
    assert_eq!(sh_quote("it's"), r"'it'\''s'");
}

#[test]
fn the_helper_must_sit_in_the_directory_it_is_looked_for_in() {
    let dir = crate::temp::dir();
    let error = helper_in(dir.path()).expect_err("nothing there yet");
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert!(
        error.to_string().contains(HELPER_NAME),
        "the message names what packaging must ship: {error}"
    );

    let placed = dir
        .path()
        .join(format!("{HELPER_NAME}{}", std::env::consts::EXE_SUFFIX));
    std::fs::write(&placed, b"").expect("place helper");
    assert_eq!(helper_in(dir.path()).expect("found"), placed);
}

#[test]
fn a_parent_header_is_read_out_of_the_headers_alone() {
    // A shallow edge keeps the header its parsed `%P` lost; a first commit
    // never had one.
    assert!(has_parent_header(
        b"tree aaa\nparent bbb\nauthor a <a@e> 1 +0000\n\nsubject\n"
    ));
    assert!(!has_parent_header(
        b"tree aaa\nauthor a <a@e> 1 +0000\n\nsubject\n"
    ));
    // Past the blank line it is message, not header.
    assert!(!has_parent_header(
        b"tree aaa\nauthor a <a@e> 1 +0000\n\nparent process died\n"
    ));
    // A CR does not hide the header.
    assert!(has_parent_header(
        b"tree aaa\r\nparent bbb\r\n\r\nsubject\r\n"
    ));
    // A merge has two, and either says there is a parent.
    assert!(has_parent_header(
        b"tree aaa\nparent bbb\nparent ccc\n\ns\n"
    ));
}

#[test]
fn apply_plan_writes_the_plan_over_the_todo_file() {
    let dir = crate::temp::dir();
    let todo = dir.path().join("todo");
    std::fs::write(&todo, "pick aaa one\npick bbb two\n").expect("write todo");
    let applied = apply_plan("pick bbb two\ndrop aaa one\n", &todo).expect("apply");
    assert_eq!(applied, Applied::Installed);
    assert_eq!(
        std::fs::read_to_string(&todo).expect("read"),
        "pick bbb two\ndrop aaa one\n"
    );
}

/// git's todo holds a commit the plan does not name — one that landed on
/// the branch after the plan was made: nothing is written, neither the
/// todo nor a message, and the helper fails the rebase rather than drop it.
#[test]
fn a_todo_with_a_commit_the_plan_does_not_name_is_left_as_git_wrote_it() {
    let dir = crate::temp::dir();
    let state = dir.path().join("rebase-merge");
    std::fs::create_dir(&state).expect("the state folder git makes");
    let todo = state.join("git-rebase-todo");
    let generated = "pick aaa one\npick bbb two\npick ccc landed since\n";
    std::fs::write(&todo, generated).expect("write todo");
    let applied = apply_plan(
        "pick aaa one\nexec first\npick bbb two\n\0new words\n",
        &todo,
    )
    .expect("apply");
    assert_eq!(
        applied,
        Applied::Moved {
            strays: vec!["pick ccc landed since".to_string()]
        }
    );
    assert_eq!(std::fs::read_to_string(&todo).expect("read"), generated);
    assert!(!state.join("platitude-reword-1").exists());
}

/// A framed plan comes back whole, and only whole: cut at any byte, its
/// head eaten at any byte, or nothing at all is no plan.
#[test]
fn only_a_whole_framed_plan_comes_back() {
    let plan = "pick bbb two\nexec x\npick aaa one\n\0new words\n";
    let sent = framed(plan);
    assert_eq!(unframed(&sent), Some(plan));
    for cut in 0..sent.len() {
        assert_eq!(unframed(&sent[..cut]), None, "cut at {cut}");
    }
    for eaten in 1..sent.len() {
        assert_eq!(unframed(&sent[eaten..]), None, "head eaten to {eaten}");
    }
    assert_eq!(unframed(""), None);
}

/// The messages after the plan's todo go beside git's todo, numbered as
/// the `exec` lines read them, and git's todo gets the todo alone.
#[test]
fn apply_plan_puts_each_message_beside_the_todo() {
    let dir = crate::temp::dir();
    let state = dir.path().join("rebase-merge");
    std::fs::create_dir(&state).expect("the state folder git makes");
    let todo = state.join("git-rebase-todo");
    let plan = "pick aaa one\nexec first\npick bbb two\nexec second\n\0one\n\0two\n\nbody\n";
    std::fs::write(&todo, "pick aaa one\npick bbb two\n").expect("write todo");
    apply_plan(plan, &todo).expect("apply");
    let read = |path: PathBuf| std::fs::read_to_string(path).expect("read");
    assert_eq!(
        read(todo),
        "pick aaa one\nexec first\npick bbb two\nexec second\n"
    );
    assert_eq!(read(state.join("platitude-reword-1")), "one\n");
    assert_eq!(read(state.join("platitude-reword-2")), "two\n\nbody\n");
}

/// Sized like a history and reordered end to end, because done as a scan
/// either half of the merge goes with the square of the range (ci/baseline
/// の code-costs-windows-x64.md §todo の突き合わせ).
#[test]
fn a_reordered_plan_the_size_of_a_history_keeps_every_ref_with_its_commit() {
    // Leading characters that differ, the way a real abbreviation does: a
    // zero-padded counter shares its first nine with every other one.
    fn oid(i: usize) -> String {
        let h = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        format!("{h:016x}{i:024x}")
    }
    const ROWS: usize = 20_000;
    const EVERY: usize = 10;

    let mut generated = String::new();
    for i in 0..ROWS {
        generated.push_str(&format!("pick {} subject {i}\n", &oid(i)[..9]));
        if i % EVERY == 0 {
            generated.push_str(&format!("update-ref refs/heads/b{i}\n"));
        }
    }
    // Back to front: the order a scan pays most for.
    let mut plan = String::new();
    for i in (0..ROWS).rev() {
        plan.push_str(&format!("pick {} subject {i}\n", oid(i)));
    }

    let merged = merge_todo(&plan, &generated);
    assert!(merged.strays.is_empty(), "{:?}", merged.strays);
    let lines: Vec<&str> = merged.text.lines().collect();
    assert_eq!(lines.len(), ROWS + ROWS / EVERY);
    for (at, line) in lines.iter().enumerate() {
        let Some(rest) = line.strip_prefix("update-ref refs/heads/b") else {
            continue;
        };
        let owner: usize = rest.parse().expect("the branch names its commit");
        assert_eq!(
            lines[at - 1],
            format!("pick {} subject {owner}", oid(owner)),
            "the ref line follows its own commit wherever the plan put it"
        );
    }
}
