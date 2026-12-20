//! The command started: in a container of the line's own, or where it
//! stands.

use std::io::IsTerminal;
use std::path::Path;
use std::process::{Command, Stdio};

use super::housekeeping::housekeeping;
use super::image::IMAGE;
use super::mounts::{
    DEMO_MOUNT, OUT_MOUNT, REGISTRY_MOUNT, TARGET_MOUNT, WORK, mount_path, qmltest_mount, volume,
};
use super::{engine, environment, own, runner};
use crate::keepsakes;

/// `copy` is the name of the prepared task runner the line starts from
/// ([`runner`]).
///
/// `step` is the mark a gate ends the container by once it has ended this
/// launcher ([`own`]). One without it is left to its command: it cannot
/// reach this checkout's copies (`runner::SCRIPT`), and the volume's cargo
/// lock it holds the next build waits out under its own ceiling
/// (`watched::run_step`).
pub(super) fn in_container(
    root: &Path,
    tag: &str,
    command: &[String],
    shell: bool,
    copy: Option<&str>,
    note: Option<&Path>,
    step: Option<&str>,
) -> Result<(), String> {
    // Ahead of the mounts below: every host-side container that names a
    // checkout's volumes starts here.
    housekeeping(root)?;
    let mut cmd = carried(step);
    // The tree's gate note, read-only, for the one line that has to
    // read it late (`runner::note_of`). It cannot come in through
    // `/work`: the build volume covers the `target` it stands in.
    if let Some(note) = note {
        cmd.arg("--volume")
            .arg(format!("{}:{}:ro", mount_path(note), runner::NOTE_MOUNT));
    }
    // A terminal only when there is one to attach: the engine refuses
    // --tty outright when the harness runs this with a pipe for stdin.
    if std::io::stdin().is_terminal() {
        cmd.arg("--interactive")
            .arg("--tty")
            .stdin(Stdio::inherit());
    }
    cmd.arg("--volume")
        .arg(format!("{}:{WORK}", mount_path(root)))
        .arg("--volume")
        .arg(format!("{}:{TARGET_MOUNT}", volume(root, "target")))
        .arg("--volume")
        .arg(format!("{IMAGE}-registry:{REGISTRY_MOUNT}"))
        .arg("--volume")
        .arg(format!("{}:{DEMO_MOUNT}", volume(root, "demo")))
        .arg("--workdir")
        .arg(WORK)
        // The checkout is mounted, so a run says which side it ran on
        // (`verify::observed`) and keeps its temporary files to the
        // container's own `/tmp` (`verify::run`).
        .arg("--env")
        .arg(format!("{}=1", environment::IN_CONTAINER));
    given_commit(&mut cmd, root);

    qmltest_mount(&mut cmd, root)?;

    let mut inside = command.to_vec();
    // Kept in scope past the run below: the directory behind `/out` is
    // this run's for as long as this value lives.
    let keepsake = keepsakes::bridge(&mut inside, keepsakes::Landing::Whole(OUT_MOUNT))?;
    if let Some(out) = &keepsake {
        cmd.arg("--volume")
            .arg(format!("{}:{OUT_MOUNT}", mount_path(&out.dir)));
    }

    cmd.arg(tag);
    if shell {
        cmd.arg("bash");
    } else {
        cmd.args(watched_from_inside(
            &inside,
            copy.map(|name| runner::at(root, name)).as_deref(),
        ));
    }
    // Through the budget's runner (`crate::budget::watched`): the
    // container goes on running when the launcher is killed. It sees the
    // engine's CLI only; a container whose CLI was killed too is its
    // mark's to find, or the engine's `ps`.
    let status = crate::budget::watched(&mut cmd)
        .map_err(|e| format!("failed to run {}: {e}", engine::NAME))?;
    if status.success() {
        // The line as typed: the one `bridge` wrote says
        // `--no-board` whether or not the caller did.
        keepsakes::onto_the_board(keepsake.as_ref().map(|out| out.dir.as_path()), command);
        return Ok(());
    }
    Err(match status.code() {
        Some(code) => format!("the run in {tag} exited {code}"),
        None => format!("the run in {tag} was killed"),
    })
}

/// The files whose bytes decide what a cargo in there resolves, as the
/// mount hands them over: the three at the root and every member's own
/// manifest (a glob, so a new member counts). The host's side of the same
/// evidence reads the same set (`gate::evidence::read_to_resolve`).
const READ_TO_RESOLVE: [&str; 4] = [
    "Cargo.lock",
    "Cargo.toml",
    ".cargo/config.toml",
    "crates/*/Cargo.toml",
];

/// The command with a look at those files bracketed around it. A
/// container is `--rm`, so nothing survives it that it did not say while
/// it ran: a later look sees a mount that has since settled. Both looks
/// are printed only if the command fails.
///
/// `bytes=0` on the near side of a failure says this container was handed
/// an empty file. Both ends intact says nothing about the read cargo
/// itself made in between.
///
/// A line that starts from a prepared task runner ([`runner`]) gets a
/// guard instead: a look would start a `cargo --version` on every red
/// step, the very thing the copy exists to stop. The guard names the
/// copy's one failure — not prepared — where `sh` would say `not found`.
/// The line the command was is printed either way.
///
/// The wrapping `sh` is the container's PID 1: looking at the processes
/// in there, the command being run is its child.
fn watched_from_inside(inside: &[String], copy: Option<&str>) -> Vec<String> {
    // The line as the container was handed it, on either road: what a red
    // step leaves for a reader who was not standing there.
    let ran = "printf 'pgg-probe ran'; for w in \"$@\"; do printf ' [%s]' \"$w\"; done; echo\n";
    let script = match copy {
        Some(copy) => format!(
            "if [ ! -x {copy} ]; then\n  echo \"pgg-runner {copy} is not here — this run's \
             task runner was not prepared, and nothing here falls back to cargo\"\n  \
             exit 127\nfi\n\"$@\"\ncode=$?\n\
             if [ \"$code\" -ne 0 ]; then\n  {ran}fi\nexit \"$code\"\n"
        ),
        // Unquoted so the glob is the shell's to expand; a pattern that
        // matches nothing stays as typed and is reported absent.
        // `${f#/work/}`: the name as the host's side of the evidence
        // spells it.
        None => {
            let looks = READ_TO_RESOLVE
                .map(|file| format!("{WORK}/{file}"))
                .join(" ");
            format!(
                "look() {{\n  for f in {looks}; do\n    \
                 if [ -f \"$f\" ]; then echo \"pgg-probe $1 ${{f#{WORK}/}} \
                 bytes=$(wc -c < \"$f\") sha=$(sha256sum \"$f\" | cut -c1-16)\"; \
                 else echo \"pgg-probe $1 ${{f#{WORK}/}} absent\"; fi\n  done\n}}\n\
                 before=$(look before)\n\"$@\"\ncode=$?\n\
                 if [ \"$code\" -ne 0 ]; then\n  echo \"$before\"\n  look after\n  \
                 echo \"pgg-probe cargo $(cargo --version 2>&1)\"\n  {ran}\
                 fi\nexit \"$code\"\n"
            )
        }
    };
    let mut line = vec![
        "sh".to_string(),
        "-c".to_string(),
        script,
        IMAGE.to_string(),
    ];
    line.extend(inside.iter().cloned());
    line
}

/// An engine's `run` already carrying this command's announcement to a
/// measurement and its ticket, neither of which the container may take
/// again (`still::UNDER`, `budget::HELD`).
///
/// Every container starts here: a road that forgot a mark would count the
/// machine twice — the launcher holding weight while what it started
/// queues for its own, a pair where neither half can move. `here` marks
/// its child through `budget::under`, and an `exec` into the gate's
/// container takes [`marked`] (`container::exec_line`).
///
/// No stdin: nothing in there reads one it was not given a terminal for
/// (`in_container` hands the terminal over).
///
/// `step`: the mark the container is brought up under ([`own`]).
pub(super) fn carried(step: Option<&str>) -> Command {
    let mut cmd = engine::command();
    cmd.arg("run").arg("--rm").stdin(Stdio::null());
    marked(&mut cmd);
    if let Some(mark) = step {
        own::labelled(&mut cmd, mark);
    }
    cmd
}

/// The two marks, on a `run` or an `exec` — one place, so
/// that no road can carry one and forget the other.
pub(super) fn marked(cmd: &mut Command) {
    for mark in [crate::still::UNDER, crate::budget::HELD] {
        cmd.arg("--env").arg(format!("{mark}=1"));
    }
}

/// The commit the mounted checkout stands at and the tags on it, for the
/// app's build.rs to name the build by: inside, a worktree's `.git` names
/// a host path nothing mounts, so git there cannot answer. Read on every
/// start, never kept — a container lives for one commit at most.
pub(super) fn given_commit(cmd: &mut Command, root: &Path) {
    let dir = root.display().to_string();
    let head = crate::subprocess::git_query(&dir, &["rev-parse", "--verify", "-q", "HEAD"]);
    let tags = crate::subprocess::git_query(&dir, &["tag", "--points-at", "HEAD"]);
    cmd.arg("--env")
        .arg(format!(
            "PLATITUDE_GIVEN_COMMIT={}",
            head.unwrap_or_default()
        ))
        .arg("--env")
        .arg(format!(
            "PLATITUDE_GIVEN_TAGS={}",
            tags.unwrap_or_default()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        ));
}

pub(super) fn here(root: &Path, command: &[String]) -> Result<(), String> {
    let (program, arguments) = command.split_first().ok_or("nothing to run")?;
    let mut cmd = Command::new(program);
    cmd.args(arguments).current_dir(root);
    // Under this command's ticket, as the container's contents are
    // ([`carried`] says why).
    crate::budget::under(&mut cmd);
    let status =
        crate::budget::watched(&mut cmd).map_err(|e| format!("failed to run {program}: {e}"))?;
    if status.success() {
        return Ok(());
    }
    // The child's own code, the way the container path reports it — a
    // runner carries a child's exit through.
    Err(match status.code() {
        Some(code) => format!("the command exited {code}"),
        None => "the command was killed".into(),
    })
}

#[cfg(test)]
mod tests;
