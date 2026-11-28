//! What the replay presets' hold stands on, held to git: a rebase runs
//! `post-commit` once for every commit it replays, at the root of the main
//! worktree, with `rebase-merge/msgnum` counting them — and the guard lets
//! the first of them alone through to the hold.

use std::ops::Range;
use std::path::Path;

use super::{FIRST_STEP_ONLY, REPLAY_COMMITS, REPLAY_STOP_AT};

/// A recorder in the preset's hook's place: `guard`, then a body that
/// writes the step the rebase is at to `log` — outside `.git`, beside the
/// worktree — or `-` for a commit outside a rebase.
fn record_steps(work: &Path, guard: &str, log: &Path) {
    let log = log.display().to_string().replace('\\', "/");
    let script = format!(
        "#!/bin/sh\n{guard}[ -f .git/rebase-merge/msgnum ] && read -r step < \
         .git/rebase-merge/msgnum\nprintf '%s\\n' \"${{step:--}}\" >> '{log}'\n"
    );
    super::super::remote::install_hook(&work.join(".git").join("hooks"), "post-commit", &script)
        .expect("the recorder in the hook's place");
}

/// `git rebase base` in `work`, run to wherever it ends as the preset's
/// own git runs — under the gitconfig it was built with — and with no
/// verify-ui run around it.
fn rebase_onto_base(work: &Path) -> std::process::Output {
    let root = work.parent().expect("a run's root");
    let mut command = std::process::Command::new("git");
    command
        .args(["rebase", "base"])
        .current_dir(work)
        .env(
            "GIT_CONFIG_GLOBAL",
            root.join(super::super::BUILD_GITCONFIG),
        )
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EDITOR", "true")
        .env_remove("_PGG_SHOT_DIR");
    super::super::repo::output_of(&mut command).expect("git runs")
}

/// The steps `steps` names, one to a line, as the recorder writes them.
fn logged(steps: Range<u64>) -> String {
    steps
        .map(|step| step.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

/// A file's text without its last newline; nothing for a file not there.
fn read(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .trim_end()
        .to_string()
}

/// A run of `preset` with its hook swapped for a recorder behind `guard`,
/// rebased onto `base`: what the rebase answered, the steps the recorder
/// logged, and the step `msgnum` was left at (empty once the rebase is
/// over).
fn replayed(preset: &str, guard: &str) -> (std::process::Output, String, String) {
    let work = crate::demo::create(preset, None).expect("a run of the preset");
    let log = work.with_file_name("post-commit.log");
    record_steps(&work, guard, &log);
    let out = rebase_onto_base(&work);
    let at = read(&work.join(".git").join("rebase-merge").join("msgnum"));
    let steps = read(&log);
    let root = work.parent().expect("a run's root");
    std::fs::remove_dir_all(root).expect("the run's root, cleared");
    (out, steps, at)
}

/// `replay` runs to its end: the hook ran at every step in order, and the
/// guard let the first alone through.
#[test]
fn a_replay_runs_the_hook_at_every_step_and_the_guard_passes_the_first_alone() {
    let (out, steps, _) = replayed("replay", "");
    assert!(
        out.status.success(),
        "the replay ran to its end: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        steps,
        logged(1..REPLAY_COMMITS + 1),
        "one run a step, counted"
    );

    let (out, steps, _) = replayed("replay", FIRST_STEP_ONLY);
    assert!(
        out.status.success(),
        "the replay ran to its end: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(steps, "1", "the guard let through");
}

/// `replay-stop` stops on its conflict at [`REPLAY_STOP_AT`]: the hook ran
/// at the steps before it, and the guard still let the first alone through.
#[test]
fn a_replay_stops_at_its_conflict_with_the_hook_run_at_every_step_before() {
    let (out, steps, at) = replayed("replay-stop", "");
    assert!(!out.status.success(), "the replay stopped");
    assert_eq!(at, REPLAY_STOP_AT.to_string(), "the step it stopped at");
    assert_eq!(steps, logged(1..REPLAY_STOP_AT), "one run a step committed");

    let (out, steps, at) = replayed("replay-stop", FIRST_STEP_ONLY);
    assert!(!out.status.success(), "the replay stopped");
    assert_eq!(at, REPLAY_STOP_AT.to_string(), "the step it stopped at");
    assert_eq!(steps, "1", "the guard let through");
}
