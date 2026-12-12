//! The launch guard: a real window and a process nothing ends both take
//! something from the sessions beside this one, and a launch someone reads
//! the output of takes the turn it was started from.

use super::approval::GUI_APPROVAL_FLAG;
use super::git::{unquote, xtask_verb};
use super::payload::{bool_field, string_field};
use super::shell::shell_segments;
use crate::seats::worktree_root;

/// PreToolUse(Bash|PowerShell): a real window covers the screen, and on
/// Windows an unsupervised process holds its binary against the next
/// build's link.
/// Only worktree sessions are held to it — a launch in the primary
/// checkout is the user's own (CLAUDE.md ビルド・テスト). Answers whether
/// it refused.
pub(super) fn pre_launch(input: &str) -> Result<bool, String> {
    let Some(command) = string_field(input, "command") else {
        return Ok(false);
    };
    // Before the approval flag and in any tree: the flag grants a window,
    // and a read launch takes the turn wherever it starts.
    if reads_the_launch(&command) {
        println!(
            "{{\"hookSpecificOutput\":{{\"hookEventName\":\"PreToolUse\",\
             \"permissionDecision\":\"deny\",\"permissionDecisionReason\":\
             \"A launch runs unread — no pipe, no command substitution. On \
             Windows the window it starts inherits the write end of the shell's pipe and \
             holds it open for as long as it lives, so the reader never sees \
             end-of-file: the call does not come back until the window closes, \
             and until then the turn cannot end and whatever the user types \
             next waits in the queue. Measured: piped launches came back after \
             23s to 603s (the tool's own timeout), the same launch without a \
             pipe after 8.7s. `cargo xtask launch` prints three lines, so there \
             is nothing to trim — run it on its own, report, and end the \
             turn.\"}}}}"
        );
        return Ok(true);
    }
    if !launch_segments(&command).is_empty() && bool_field(input, "run_in_background") == Some(true)
    {
        println!(
            "{{\"hookSpecificOutput\":{{\"hookEventName\":\"PreToolUse\",\
             \"permissionDecision\":\"deny\",\"permissionDecisionReason\":\
             \"A launch is foreground work. It reaps this tree's stale \
             runs, builds, starts the window detached and answers, all in the \
             foreground; a background task leaves the session busy \
             until it lands and then wakes the agent again, for a window \
             already up. Run it in the foreground \
             (raise the tool's timeout if the release build needs it), report, \
             and end the turn.\"}}}}"
        );
        return Ok(true);
    }
    if command.contains(GUI_APPROVAL_FLAG) {
        return Ok(false);
    }
    let cwd = string_field(input, "cwd").unwrap_or_default();
    let objections = launch_objections(&command, &cwd);
    if objections.is_empty() {
        return Ok(false);
    }
    println!(
        "{{\"hookSpecificOutput\":{{\"hookEventName\":\"PreToolUse\",\
         \"permissionDecision\":\"deny\",\"permissionDecisionReason\":\
         \"Starting the app this way from a worktree takes something the \
         sessions beside it need: {}. Headless verification takes nothing: \
         use {} or `{}`; those commands provide the automation and parent \
         kill guard. Offscreen QPA alone does not supervise a raw app \
         process. If the user asked for a real window in so many words, run \
         the same command again with {}=1 in front of it.\"}}}}",
        objections.join("; "),
        crate::verify::UI.instruction(),
        crate::linux::VERIFY.line(),
        GUI_APPROVAL_FLAG
    );
    Ok(true)
}

/// Whether `command` puts a reader (a pipe or a substitution) on `cargo
/// xtask launch`'s output. On Windows the detached window inherits the
/// pipe's write end, so the reader never sees end-of-file. A redirect has
/// no reader; `verify-ui` and `cargo run` end or hold their app themselves.
fn reads_the_launch(command: &str) -> bool {
    launch_segments(command)
        .iter()
        .any(|segment| segment.contains('|') || segment.contains("$("))
}

/// The commands in the line that start the detached window.
fn launch_segments(command: &str) -> Vec<&str> {
    shell_segments(command)
        .into_iter()
        .filter(|segment| {
            // A substitution wraps the launch in parentheses, which would
            // otherwise stick to the verb.
            let bare = segment.replace(['(', ')'], " ");
            let tokens: Vec<&str> = bare.split_whitespace().collect();
            xtask_verb(&tokens, "launch")
        })
        .collect()
}

/// What `command`, run from `cwd`, would take from the sessions beside it;
/// empty when it starts no app or the session is in no worktree.
fn launch_objections(command: &str, cwd: &str) -> Vec<String> {
    let Some(root) = worktree_root(cwd) else {
        return Vec::new();
    };
    // `xtask launch` reaps and builds its own tree; only the window is
    // left to object to.
    if xtask_verb(&command.split_whitespace().collect::<Vec<_>>(), "launch") {
        return vec![
            "it opens a real window over whatever is on the screen, which is \
             what `xtask launch` is for"
                .to_string(),
        ];
    }
    let Some(launch) = launch(command) else {
        return Vec::new();
    };
    let mut objections = Vec::new();
    if !(command.contains("QT_QPA_PLATFORM") && command.contains("offscreen")) {
        objections.push(
            "it sets no QT_QPA_PLATFORM=offscreen, so it opens a real window \
             over whatever is on the screen"
                .to_string(),
        );
    }
    objections.push(format!(
        "it launches the app without a parent watchdog; offscreen QPA alone \
         does not bound the process lifetime — use `{}` or `{}`",
        crate::verify::UI.line(),
        crate::linux::VERIFY.line()
    ));
    if let Some(binary) = launch.binary {
        let resolved = resolve(cwd, binary);
        if !resolved.to_lowercase().starts_with(&root.to_lowercase()) {
            objections.push(format!(
                "the binary is {resolved}, outside this worktree — the tree \
                 that owns it has to link that file, which a run holds on Windows"
            ));
        }
    }
    objections
}

/// A start of the app found in a shell line.
struct Launch<'a> {
    /// The binary's path as the command names it; `None` for `cargo run`,
    /// which builds in this tree.
    binary: Option<&'a str>,
}

/// The first start of the app in `command`, if any. `cargo xtask verify-ui`
/// needs no exception: it names no binary and is not `cargo run`.
fn launch(command: &str) -> Option<Launch<'_>> {
    let tokens: Vec<&str> = command.split_whitespace().collect();
    let mut index = 0;
    while index < tokens.len() {
        let token = unquote(tokens[index]);
        index += 1;
        if names_the_binary(token) {
            return Some(Launch {
                binary: Some(token),
            });
        }
        if token != "cargo" || tokens.get(index).map(|t| unquote(t)) != Some("run") {
            continue;
        }
        let arguments: Vec<&str> = tokens[index + 1..]
            .iter()
            .take_while(|token| !matches!(**token, "&&" | "||" | ";" | "|" | "--"))
            .map(|token| unquote(token))
            .collect();
        // Another named package is someone else's binary (xtask, usually);
        // unnamed, the default members' binaries include the app's, so the
        // line counts as the app's start.
        let package = arguments
            .iter()
            .position(|argument| matches!(*argument, "-p" | "--package"))
            .and_then(|at| arguments.get(at + 1));
        if package.is_none_or(|package| *package == "platitude-app") {
            return Some(Launch { binary: None });
        }
    }
    None
}

/// Whether `token` names the app's binary. The repository directory is
/// called platitude-gg too, so the bare name counts only under `target`.
fn names_the_binary(token: &str) -> bool {
    let path = token.replace('\\', "/");
    let Some(name) = path.rsplit('/').next() else {
        return false;
    };
    name.eq_ignore_ascii_case("platitude-gg.exe")
        || (name == "platitude-gg" && path.split('/').any(|segment| segment == "target"))
}

/// `path` as the shell would reach it from `cwd`, with `.` and `..` folded
/// out so that a way back up into another tree shows in the text.
pub(super) fn resolve(cwd: &str, path: &str) -> String {
    let path = path.replace('\\', "/");
    let rooted = path.starts_with('/');
    // A drive letter is the other way a Windows path says it starts at a root.
    let absolute = rooted || path.as_bytes().get(1) == Some(&b':');
    let joined = if absolute {
        path
    } else {
        format!("{}/{path}", cwd.replace('\\', "/"))
    };
    let mut segments: Vec<&str> = Vec::new();
    for segment in joined.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            other => segments.push(other),
        }
    }
    let mut resolved = segments.join("/");
    if joined.starts_with('/') {
        resolved.insert(0, '/');
    }
    resolved
}

#[cfg(test)]
mod tests {
    use super::{launch_objections, reads_the_launch, resolve};

    const IN_WORKTREE: &str = "C:/Users/x/IdeaProjects/platitude-gg/.claude/worktrees/launch";
    const PRIMARY: &str = "C:/Users/x/IdeaProjects/platitude-gg";

    #[test]
    fn refuses_a_worktree_launch_that_opens_a_window_or_keeps_the_binary() {
        let window = launch_objections("./target/release/platitude-gg.exe", IN_WORKTREE);
        assert_eq!(window.len(), 2, "{window:?}");
        assert!(window[0].contains("QT_QPA_PLATFORM"));
        assert!(window[1].contains("parent watchdog"));

        let offscreen_only = launch_objections(
            "QT_QPA_PLATFORM=offscreen ./target/release/platitude-gg",
            IN_WORKTREE,
        );
        assert_eq!(offscreen_only.len(), 1, "{offscreen_only:?}");
        assert!(offscreen_only[0].contains("parent watchdog"));

        let by_cargo = launch_objections("cargo run --release", IN_WORKTREE);
        assert_eq!(by_cargo.len(), 2, "{by_cargo:?}");
    }

    #[test]
    fn lets_the_headless_shapes_through() {
        for command in [
            "cargo xtask verify-ui commit --preset basic",
            "cargo xtask demo-repo basic",
            // A container start has no display to take and does not hold
            // this tree's binary.
            "cargo xtask linux test -p platitude-core",
            "cargo xtask linux verify-ui commit --preset basic",
            "cargo build --release",
            "cargo run --quiet -p xtask -- hook pre-write",
            "cargo run --quiet -p xtask --profile hooks -- hook pre-write",
            "cd C:/Users/x/IdeaProjects/platitude-gg && git status",
        ] {
            assert!(
                launch_objections(command, IN_WORKTREE).is_empty(),
                "{command}"
            );
        }
    }

    #[test]
    fn refuses_the_binary_of_another_tree_and_leaves_this_one_alone() {
        let elsewhere = launch_objections(
            "QT_QPA_PLATFORM=offscreen \
             ../../../target/release/platitude-gg.exe",
            IN_WORKTREE,
        );
        assert_eq!(elsewhere.len(), 2, "{elsewhere:?}");
        assert!(
            elsewhere
                .iter()
                .any(|reason| reason.contains("parent watchdog"))
        );
        assert!(
            elsewhere
                .iter()
                .any(|reason| reason.contains("outside this worktree")),
            "{elsewhere:?}"
        );

        let named_absolutely = launch_objections(
            "QT_QPA_PLATFORM=offscreen \
             \"C:\\Users\\x\\IdeaProjects\\platitude-gg\\.claude\\worktrees\\launch\\target\\release\\platitude-gg.exe\"",
            IN_WORKTREE,
        );
        assert_eq!(named_absolutely.len(), 1, "{named_absolutely:?}");
        assert!(named_absolutely[0].contains("parent watchdog"));
    }

    #[test]
    fn holds_only_worktree_sessions_to_it() {
        assert!(
            launch_objections("./target/release/platitude-gg.exe", PRIMARY).is_empty(),
            "a launch asked for in the primary checkout is the user's own"
        );
    }

    #[test]
    fn folds_a_way_back_up_out_of_the_path() {
        assert_eq!(resolve("C:/a/b/c", "../../x/app.exe"), "C:/a/x/app.exe");
        assert_eq!(
            resolve("C:/a/b", "./target/app.exe"),
            "C:/a/b/target/app.exe"
        );
        assert_eq!(resolve("/home/x/w", "../t/app"), "/home/x/t/app");
        assert_eq!(resolve("/home/x/w", "/opt/app"), "/opt/app");
    }

    #[test]
    fn refuses_a_launch_whose_output_something_waits_on() {
        for command in [
            "PGGDEV_ALLOW_GUI=1 cargo xtask launch 2>&1 | tail -4",
            "PGGDEV_ALLOW_GUI=1 cargo xtask launch --no-build | Select-Object -Last 3",
            "pid=$(PGGDEV_ALLOW_GUI=1 cargo xtask launch)",
        ] {
            assert!(reads_the_launch(command), "{command}");
        }
    }

    #[test]
    fn lets_through_a_launch_nothing_is_waiting_on() {
        for command in [
            "PGGDEV_ALLOW_REBASE=1 git rebase main && PGGDEV_ALLOW_GUI=1 cargo xtask launch",
            // Nobody reads a file, and stderr joining stdout adds no reader.
            "PGGDEV_ALLOW_GUI=1 cargo xtask launch > launch.log 2>&1",
            // The pipe belongs to the command beside it.
            "git rebase main 2>&1 | tail -2 && PGGDEV_ALLOW_GUI=1 cargo xtask launch",
            // These two end their app themselves, so their reader sees an end.
            "cargo xtask verify-ui commit --preset basic | tail -5",
            "cargo run --release -p platitude-app 2>&1 | tail -50",
        ] {
            assert!(!reads_the_launch(command), "{command}");
        }
    }

    #[test]
    fn objects_to_an_xtask_launch_only_for_its_window() {
        let objections = launch_objections("cargo xtask launch", IN_WORKTREE);
        assert_eq!(objections.len(), 1, "{objections:?}");
        assert!(objections[0].contains("real window"));
        assert!(
            launch_objections("cargo xtask launch", PRIMARY).is_empty(),
            "a primary-checkout launch is the user's own"
        );
    }
}
