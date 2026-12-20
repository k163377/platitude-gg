//! Two roads: each file in a `qmltestrunner` of its own, several of them
//! standing side by side ([`at_once`]) — the daily and the pre-merge gates:
//! a process shares Qt's type registration and plugin bookkeeping with
//! nothing —, or every file in one process (`--together`, the whole gate's
//! alone). A red of the second that the first does not show says the files
//! are not independent of each other, and names where the one-process run
//! first broke ([`together_verdict`]).

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use super::evidence::{run_name, sweep, with_evidence};
use super::files::{TESTS, chosen, tests_in};
use super::log::{Came, outcomes, short_of};
use super::runner::{Ran, Setup, compiled_qml_place, runner, runner_on};
use super::staging::{stage, work_rel};
use crate::subprocess::log_text;

/// The most runners that stand side by side ([`at_once`]). The gate's
/// budget weighs the step as light whatever this is
/// (`budget::unit::weight_of`).
const SIDE_BY_SIDE: usize = 4;

/// How many files' runners stand at once: a file's cost is its own waits on
/// the product's timers, not the processor, so runners side by side divide
/// the wall clock by nearly their number (ci/baseline/code-costs §テストと
/// ハーネス). A quarter of the processors, so the gate's verbs beside them
/// keep theirs.
fn at_once() -> usize {
    let cpus = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    (cpus / 4).clamp(1, SIDE_BY_SIDE)
}

/// The one-process run's log (`--together`), inside the staging directory.
const TOGETHER_LOG: &str = "all.txt";

pub fn run(args: &[String]) -> Result<(), String> {
    let together = args.iter().any(|arg| arg == "--together");
    if let Some(unknown) = args
        .iter()
        .find(|arg| arg.starts_with('-') && *arg != "--together")
    {
        return Err(format!(
            "unknown option {unknown:?} (qmltest takes file names, or --together alone)"
        ));
    }
    let files: Vec<String> = args
        .iter()
        .filter(|arg| *arg != "--together")
        .cloned()
        .collect();
    if together && !files.is_empty() {
        return Err("--together runs every file in one process and takes no file names".into());
    }
    let root = crate::tree::workspace_root();
    let every = tests_in(&root)?;
    if every.is_empty() {
        return Err(format!("no tst_*.qml under {TESTS}"));
    }
    let tests = chosen(&every, &files)?;
    let started = SystemTime::now();
    let work = work_rel();
    let import = stage(&root, &root.join(&work))?;
    // qmltestrunner sits in Qt's bin, which the harness shells' PATH may lack.
    let path = crate::qt::path_with_qt()?;
    let runner = runner_on(&path);
    let setup = Setup {
        root: &root,
        work: &work,
        import: &import,
        path: &path,
        runner: &runner,
    };
    let runs = Mutex::new(Vec::new());
    let verdict = if together {
        all_together(&setup, &tests, &runs)
    } else {
        // Each file owns a process: engines do not own Qt's type registration or plugin globals.
        run_each(&tests, at_once(), |test| run_one(&setup, test, &runs))
    };
    let runs = runs.into_inner().unwrap_or_else(PoisonError::into_inner);
    // Which of [`super::evidence::FAILED`]'s groups a red run is kept in: the whole suite, a selection, or the one-process run.
    let group = if together {
        "together"
    } else if files.is_empty() {
        "suite"
    } else {
        "selected"
    };
    let verdict =
        match verdict.and_then(|()| crate::qt::none_kept(&compiled_qml_place(&root, &work))) {
            Ok(()) => {
                let _ = std::fs::remove_dir_all(root.join(&work));
                Ok(())
            }
            Err(why) => Err(with_evidence(
                &setup,
                &tests,
                group,
                &runs,
                &run_name(started),
                why,
            )),
        };
    sweep(&root);
    verdict
}

/// Every file in one `qmltestrunner` (`--together`): a red here that the
/// files' own processes do not show says the files are not independent of
/// each other — state one leaves in the process for the next, or Qt's
/// process-wide type registration and plugin bookkeeping.
///
/// One form of it: from one file onwards every file fails its `compile()`
/// with `Cannot install element '…' into protected module 'QtQuick'`, and
/// each is green on its own. Qt holds the module locked and no longer finds
/// its name in the table of loaded plugins. The likely way there: that name
/// is read in place from the compiled QML of the first file that imported
/// the module, and on Windows such a file reads as zeros once another
/// process's rename has replaced it (`platitude-app` qml_cache). The
/// runners are told to keep and read no such file
/// ([`super::runner::given`]), so the same words again point to another
/// cause.
fn all_together(setup: &Setup, tests: &[String], runs: &Mutex<Vec<Ran>>) -> Result<(), String> {
    let said = match runner(setup, TESTS, TOGETHER_LOG, runs) {
        // A run that stopped part-way leaves the rest unmentioned, which a
        // count of failures reads as a pass ([`super::log::unfinished_in`]).
        Ok(text) => match short_of(setup.root, tests, &text) {
            Ok(()) => {
                println!("qmltest: PASS ({} file(s), one process)", tests.len());
                return Ok(());
            }
            Err(why) => why,
        },
        Err(why) => why,
    };
    // The log on disk, not `said`: a killed run's words are the kill.
    let log = log_text(&setup.root.join(setup.work).join(TOGETHER_LOG));
    Err(together_verdict(&said, &outcomes(setup.root, tests, &log)))
}

/// The red of a one-process run: where it first broke ([`first_break`]),
/// and the run's own words. What it establishes is the place, not the
/// cause; the files' own processes answer for each file alone.
fn together_verdict(said: &str, files: &[(String, Came)]) -> String {
    let place = match first_break(files) {
        Some((Some(before), first, Came::Red(why))) => {
            format!("{before} finished green, then {first} was the first to fail: {why}")
        }
        Some((None, first, Came::Red(why))) => {
            format!("{first}, the first file, failed: {why}")
        }
        Some((Some(before), first, _)) => {
            format!("{before} finished green, and the log names nothing from {first} on")
        }
        // A fault said on stderr while a file was built names no case.
        None if !files.is_empty() => {
            "every file finished green in the log, so what failed the run was said beside its cases"
                .to_string()
        }
        Some((None, _, _)) | None => "the log names no file at all".to_string(),
    };
    format!(
        "qmltest: the files did not pass together in one process — {place}. Each file in a process \
         of its own is the daily gate's answer; this run says where the one-process run broke, not \
         why. The run said: {said}"
    )
}

/// The first file that did not come out green, the file just before it
/// (green, then, if there is one), and what the log says of it.
fn first_break(files: &[(String, Came)]) -> Option<(Option<&str>, &str, &Came)> {
    let at = files.iter().position(|(_, came)| *came != Came::Green)?;
    let before = at.checked_sub(1).map(|b| files[b].0.as_str());
    Some((before, files[at].0.as_str(), &files[at].1))
}

/// Visit every selected file exactly once, including those after a failure,
/// `at_once` of them side by side. No retry replaces a red. The failures
/// come back in the files' own order, whichever runner ended first.
fn run_each(
    tests: &[String],
    at_once: usize,
    run: impl Fn(&str) -> Result<(), String> + Sync,
) -> Result<(), String> {
    let next = AtomicUsize::new(0);
    let failed = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..at_once.clamp(1, tests.len().max(1)) {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    let Some(test) = tests.get(at) else {
                        break;
                    };
                    if let Err(why) = run(test) {
                        println!("qmltest: FAIL {test}\n{why}");
                        failed
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .push((at, format!("{test}: {why}")));
                    }
                }
            });
        }
    });
    let mut failed = failed.into_inner().unwrap_or_else(PoisonError::into_inner);
    failed.sort_by_key(|(at, _)| *at);
    let failures: Vec<String> = failed.into_iter().map(|(_, why)| why).collect();
    if failures.is_empty() {
        println!(
            "qmltest: PASS ({} file(s), separate processes)",
            tests.len()
        );
        Ok(())
    } else {
        Err(format!(
            "qmltest: {} file(s) failed:\n{}",
            failures.len(),
            failures.join("\n")
        ))
    }
}

fn run_one(setup: &Setup, test: &str, runs: &Mutex<Vec<Ran>>) -> Result<(), String> {
    let text = runner(setup, test, &log_of(test), runs)?;
    // A file whose case never became true runs nothing and exits green.
    short_of(setup.root, std::slice::from_ref(&test.to_string()), &text)?;
    let totals = text
        .lines()
        .find(|line| line.starts_with("Totals:"))
        .unwrap_or("no totals line");
    println!("qmltest: ok   {test} — {totals}");
    Ok(())
}

/// The log of `test`'s run of its own, inside the staging directory.
fn log_of(test: &str) -> String {
    let stem = Path::new(test)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    format!("{stem}.txt")
}

#[cfg(test)]
mod tests;
