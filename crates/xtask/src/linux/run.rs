//! The roads a `linux` line takes: the gate's own steps, the engine's
//! witness, the command where it stands, and the command in a container.

use std::path::Path;

use super::cache::TrimTheCache;
use super::image::ensure_image;
use super::launch::{here, in_container};
use super::line::{XTASK_VERBS, command_line, stage_for};
use super::options::{Options, options};
use super::{RUNNER, bare, container, own, runner, witness};

/// Whether a `linux` line (`rest`, from its command on) brings a container
/// up: on a Linux host only `bare` does, as [`run`] has it.
pub(crate) fn brings_a_container_up(rest: &[String]) -> bool {
    !cfg!(target_os = "linux") || rest.first().is_some_and(|verb| verb == "bare")
}

pub fn run(args: &[String]) -> Result<(), String> {
    let Options {
        rebuild,
        shell,
        stage: forced_stage,
        copy,
        container,
        step,
        at,
    } = options(args)?;
    let rest = &args[at..];
    let root = crate::tree::workspace_root();
    // Both are written into a shell script and a container name, so
    // they are names and nothing else (`runner::spelled`).
    if let Some(name) = &container {
        runner::spelled(name)?;
    }
    if let Some(mark) = &step {
        runner::spelled(mark)?;
    }
    // Ahead of the ticket: neither builds, and neither may wait for room.
    match rest.first().map(String::as_str) {
        // By hand, what the gate does to a step it ends (`gate::runner`),
        // for a gate that was killed with a verb still in.
        Some("stop") => {
            return stop(
                &root,
                container.as_deref(),
                step.as_deref(),
                copy.is_some() || shell,
                rest,
            );
        }
        // By hand, what a line takes when the engine gives it no answer.
        Some("witness") => return witness::by_hand(rest, at != 0),
        _ => {}
    }
    // A prepared copy starts the task runner's own verbs only; anything
    // else is refused rather than run through cargo with the flag
    // silently dropped (`runner`).
    if let Some(name) = &copy {
        runner::spelled(name)?;
        if !runner::a_runner_verb(rest) {
            return Err(format!(
                "--runner {name} starts one of the task runner's own verbs ({}) and nothing \
                 else — got {:?}. Drop --runner to run it through cargo in there.",
                XTASK_VERBS.join(" / "),
                rest.join(" ")
            ));
        }
    }
    let command = command_line(rest, copy.as_deref().map(|name| runner::at(&root, name)));
    // The container's work (image build included) is this machine's, and
    // is counted here (`crate::budget`), ahead of every road out of this
    // verb. Everything inside the container is under this ticket
    // ([`super::launch::carried`] hands the mark across).
    let _room = crate::budget::standalone(
        &root,
        crate::budget::weight_of(&command, false),
        crate::budget::Rank::Normal,
        &format!("linux {}", rest.join(" ")),
    )?;
    // Declared after the ticket, so dropped before it ([`TrimTheCache`]).
    let _cache = TrimTheCache;
    // The verb that prepares what the others start from, on any host
    // (`runner::prepare`).
    if rest.first().is_some_and(|verb| verb == "runner") {
        return prepare_the_runner(&root, rest, step.as_deref());
    }
    // In the container even on Linux: what it asks is whether a stock
    // Ubuntu is enough.
    if rest.first().is_some_and(|verb| verb == "bare") {
        let discover = rest.iter().any(|word| word == "--discover");
        return bare::bare(&root, discover, step.as_deref());
    }
    if cfg!(target_os = "linux") {
        if shell {
            return Err("--shell has nothing to enter: this is already Linux".into());
        }
        if let Some(name) = &container {
            return Err(format!(
                "--container {name} has nothing to exec into: this is already Linux, and the \
                 command runs where it stands"
            ));
        }
        println!("already on Linux — running here, no container");
        return here(&root, &crate::keepsakes::unasked(&command));
    }

    // Announced here as well (its own xtask is under the announcement);
    // a verb run where it stands announces itself.
    let _busy = crate::still::busy(&root, "linux")?;
    // The gate's own container, already up, by `exec`: one that is not
    // there is a red step saying so, never a `run` in its place.
    if let (Some(name), Some(mark)) = (&container, &step) {
        return container::exec_in(name, &command, mark);
    }
    let stage = match &forced_stage {
        Some(name) => name.clone(),
        None => stage_for(rest).to_string(),
    };
    let tag = ensure_image(&root, &stage, rebuild)?;
    in_container(
        &root,
        &tag,
        &command,
        shell,
        copy.as_deref(),
        None,
        step.as_deref(),
    )
}

/// `runner`, typed (`rest` from the verb on). A preparation builds in
/// this checkout's volume at its one preparation container, so the line
/// names the gate it is under, which has to be the live one
/// (`runner::owned_by_the_gate`).
fn prepare_the_runner(root: &Path, rest: &[String], step: Option<&str>) -> Result<(), String> {
    let [_, name, flag, pid] = rest else {
        return Err(format!(
            "`{}` is the gate's own step — it builds in this checkout's volume and \
             stands at its one preparation container, so it runs under a gate or not \
             at all. Run `cargo xtask gate`. (got {:?})",
            RUNNER.call,
            rest[1..].join(" ")
        ));
    };
    if flag != "--gate" {
        return Err(format!(
            "linux runner takes `{}` (got {flag:?})",
            RUNNER.call
        ));
    }
    let pid = pid
        .parse::<u32>()
        .map_err(|_| format!("--gate takes the pid of the gate that sent this; got {pid:?}"))?;
    runner::prepare(root, name, pid, step)
}

/// `stop`, typed: the mark is the line's, with the container its
/// processes are in or with none for the one the step brought up, and
/// nothing else on the line may ask to start something.
fn stop(
    root: &Path,
    container: Option<&str>,
    mark: Option<&str>,
    starting: bool,
    rest: &[String],
) -> Result<(), String> {
    let Some(mark) = mark else {
        return Err(
            "stop takes --step <mark>, the step's log name after the run's — and --container \
             <name> beside it for a verb in the gate's container"
                .into(),
        );
    };
    if let Some(extra) = rest.get(1) {
        return Err(format!("stop takes no arguments (got {extra:?})"));
    }
    if starting {
        return Err("stop starts nothing: drop --runner and --shell".into());
    }
    // Exits as it found things: a stop that left something carrying
    // the mark is this command's failure, said in the same line.
    let logs = root.join("target").join("gate-logs");
    println!(
        "{}",
        match container {
            Some(name) => container::stop_step(name, mark, &logs)?,
            None => own::stop(mark, &logs)?,
        }
    );
    Ok(())
}
