//! The commit guards: the primary checkout is where this repository is
//! read, and every commit of it rides a worktree branch; a seat the film
//! verb stands in commits nothing until it is taken out.

use super::approval::MAIN_APPROVAL_FLAG;
use super::git::unquote;
use super::launch::resolve;
use crate::seats::worktree_root;
use crate::subprocess::common_git_dir;

/// Denies a commit in the primary checkout whatever it carries (CLAUDE.md
/// ビルド・テスト: the primary checkout is only read).
pub(super) fn primary_commit_denied(command: &str, cwd: &str) -> bool {
    let Some(dir) = commit_dir(command, cwd) else {
        return false;
    };
    // Only this repository, and only outside a seat.
    let (Some(session_repo), Some(target_repo)) = (common_git_dir(cwd), common_git_dir(dir)) else {
        return false;
    };
    if !session_repo.eq_ignore_ascii_case(&target_repo) {
        return false;
    }
    if worktree_root(&resolve(cwd, dir)).is_some() {
        return false;
    }
    println!(
        "{{\"hookSpecificOutput\":{{\"hookEventName\":\"PreToolUse\",\
         \"permissionDecision\":\"deny\",\"permissionDecisionReason\":\
         \"This would commit in the primary checkout, and the primary \
         checkout is only ever read: implementation, documents, settings \
         and the shared session rules all ride worktree branches, because \
         parallel sessions keep reaching for the same files and direct \
         commits to main collide with theirs (CLAUDE.md ビルド・テスト). Take a \
         seat — `{}` claims one and prints the path to enter with \
         EnterWorktree — redo the edit there, and report the branch with \
         what it was checked by (gate skill §gate を撃つ時機). If the user \
         asked for this direct commit in so many words, run the same command \
         again with {}=1 in front of it.\"}}}}",
        crate::seats::commands::TAKE.line(),
        MAIN_APPROVAL_FLAG
    );
    true
}

/// Denies a commit in a seat a film has borrowed (`film::borrowed`): the
/// film verb's edits are put in to be taken out, and a commit of them ships
/// a slot that runs any program; a tree standing at base for a build would
/// take the commit off the seat's branch.
pub(super) fn film_commit_denied(command: &str, cwd: &str) -> bool {
    let Some(tree) = filmed_seat(command, cwd) else {
        return false;
    };
    println!(
        "{{\"hookSpecificOutput\":{{\"hookEventName\":\"PreToolUse\",\
         \"permissionDecision\":\"deny\",\"permissionDecisionReason\":\
         \"A film has {tree}: it is building there (the film verb in, or the tree at base), or a \
         build was cut off, and a commit now would carry the film's edits or land off the seat's \
         branch. Once no film is running, `{}` gives the tree back; commit then.\"}}}}",
        crate::film::RESTORE.line()
    );
    true
}

/// The seat the first `git commit` in `command` would commit to, when a
/// film has it. A repository of its own under the seat — a scene's, under
/// target/ — is not the seat's.
fn filmed_seat(command: &str, cwd: &str) -> Option<String> {
    let dir = resolve(cwd, commit_dir(command, cwd)?);
    let tree = worktree_root(&dir)?;
    if !crate::film::borrowed(std::path::Path::new(&tree)) {
        return None;
    }
    (common_git_dir(&dir)? == common_git_dir(&tree)?).then_some(tree)
}

/// The repository the first `git commit` in `command` would run in:
/// `git -C <dir>`, else a `cd` that preceded it, else wherever the session
/// sits. None when the line commits nothing. Read off the line because a
/// `git add` before the commit runs only after this hook has answered.
pub(super) fn commit_dir<'a>(command: &'a str, cwd: &'a str) -> Option<&'a str> {
    let tokens: Vec<&str> = command.split_whitespace().collect();
    let mut cd_dir = None;
    let mut index = 0;
    while index < tokens.len() {
        if tokens[index] == "cd" {
            cd_dir = tokens.get(index + 1).map(|dir| unquote(dir));
            index += 2;
            continue;
        }
        if tokens[index] != "git" {
            index += 1;
            continue;
        }
        // -C and -c take a separate value, which one-token steps would read
        // as the subcommand.
        let mut git_dir = None;
        index += 1;
        while let Some(option) = tokens.get(index).filter(|token| token.starts_with('-')) {
            if *option == "-C" {
                git_dir = tokens.get(index + 1).map(|dir| unquote(dir));
            }
            index += if matches!(*option, "-C" | "-c") { 2 } else { 1 };
        }
        match tokens.get(index) {
            None => break,
            // Read no further: a `cd` quoted in the message is no directory
            // change.
            Some(&"commit") => return Some(git_dir.or(cd_dir).unwrap_or(cwd)),
            Some(_) => index += 1,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use super::{commit_dir, filmed_seat};

    const CWD: &str = "C:/x/platitude-gg";

    fn init(dir: &Path) {
        std::fs::create_dir_all(dir).expect("a directory");
        let done = Command::new("git")
            .arg("init")
            .arg("-q")
            .arg(dir)
            .status()
            .expect("git runs");
        assert!(done.success());
    }

    /// The seat's own commits stop while a film has it — its verb in, or
    /// the tree at base for a build; a scene's repository under it, a
    /// commit-free line and a seat without the film do not.
    #[test]
    fn a_seat_a_film_has_commits_nothing_of_its_own() {
        let dir = crate::yard::Yard::new("hook-film-guard");
        let seat = dir.join(".claude").join("worktrees").join("z");
        init(&seat);
        let scene = seat.join("target").join("film").join("s").join("repo");
        init(&scene);
        let (seat_cwd, scene_cwd) = (seat.display().to_string(), scene.display().to_string());
        assert_eq!(filmed_seat("git commit -m x", &seat_cwd), None);
        let payload = seat.join(crate::film::PAYLOAD);
        std::fs::create_dir_all(payload.parent().expect("a parent")).expect("a directory");
        std::fs::write(&payload, "").expect("the component");
        assert!(filmed_seat("git commit -m x", &seat_cwd).is_some());
        assert_eq!(filmed_seat("git commit -m x", &scene_cwd), None);
        assert_eq!(filmed_seat("git status", &seat_cwd), None);
        std::fs::remove_file(&payload).expect("the component goes");
        assert_eq!(filmed_seat("git commit -m x", &seat_cwd), None);
        let mark = crate::side::moved_mark(&seat);
        std::fs::create_dir_all(mark.parent().expect("a parent")).expect("a directory");
        std::fs::write(&mark, "branch worktree-z").expect("the mark");
        assert!(
            filmed_seat("git commit -m x", &seat_cwd).is_some(),
            "a tree at base for a build"
        );
    }

    #[test]
    fn finds_the_commit_however_the_line_reaches_it() {
        for command in [
            "git commit -m \"x\"",
            "git commit -am \"x\"",
            "git add . && git commit -m \"x\"",
            "git add \".claude/skills/a b/SKILL.md\" && git commit -m \"x\"",
            "git rm -r .claude/rules && git commit -m \"x\"",
            "git add it's-notes.md && git commit -m x",
        ] {
            assert_eq!(commit_dir(command, CWD), Some(CWD), "{command}");
        }
        assert_eq!(
            commit_dir("git add .claude/rules/core.md", CWD),
            None,
            "a line with no commit commits nothing"
        );
    }

    #[test]
    fn holds_the_files_the_narrow_guard_used_to_wave_through() {
        // The primary checkout writes none of these either.
        for command in [
            "git commit .claude/settings.json -m \"x\"",
            "git add CLAUDE.md && git commit -m \"x\"",
            "git commit internal-docs/notes.md -m \"x\"",
        ] {
            assert_eq!(commit_dir(command, CWD), Some(CWD), "{command}");
        }
    }

    #[test]
    fn reads_the_directory_the_commit_would_run_in() {
        assert_eq!(
            commit_dir("git -C ../.. commit -m \"x\"", CWD),
            Some("../..")
        );
        assert_eq!(
            commit_dir("cd C:/x/platitude-gg && git commit -am \"x\"", "C:/other"),
            Some("C:/x/platitude-gg")
        );
        // A -C on a staging verb is that verb's alone.
        assert_eq!(
            commit_dir("git -C ../.. add . && git commit -m \"x\"", CWD),
            Some(CWD)
        );
    }

    #[test]
    fn reads_a_message_as_text_and_not_as_machinery() {
        for command in [
            "git commit -m \"docs: cd into the seat before committing\"",
            "git commit --message=\"see .claude/skills for verbs\" CLAUDE.md",
            "git commit -m \"$(cat <<'EOF'\ndocs: cd C:/elsewhere notes\nEOF\n)\"",
        ] {
            assert_eq!(commit_dir(command, CWD), Some(CWD), "{command}");
        }
    }
}
