//! What a gate is asked and what it says: the command line, `land`'s
//! own door onto the same run, and the block both of them keep.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::deps;
use super::execute::execute;
use super::hooks::{self, install};
use super::plan::{self, Plan, Required};
use super::record::{self, Spent};

pub fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("verdict") => {
            let [old, new] = &args[1..] else {
                return Err("gate verdict takes <old> <new>".into());
            };
            let dir = std::env::current_dir().map_err(|e| e.to_string())?;
            hooks::verdict(&dir, old, new)
        }
        Some("install") => {
            let dir = match args.get(1..3) {
                Some([flag, path]) if flag == "--dir" => std::path::PathBuf::from(path),
                _ => std::env::current_dir().map_err(|e| e.to_string())?,
            };
            println!("{}", install(&dir)?);
            Ok(())
        }
        Some("deps") => deps::run(&args[1..]),
        _ => gate(args),
    }
}

/// What the command line asks of the gate.
struct Options {
    /// The tree to gate: this workspace unless `--dir` names another (a
    /// seat from the primary, a throwaway repository in the tests).
    dir: std::path::PathBuf,
    main_ref: String,
    host_only: bool,
    /// Stage 1 ([`plan::Ask::related`]); host-only too.
    related: bool,
    whole: bool,
    fresh: bool,
    dry_run: bool,
    /// Run the rest after a red ([`super::halt`]) — `--keep-going`, or `--whole`.
    keep_going: bool,
    verbs: Vec<String>,
    /// How many verify-ui verbs a side runs at once ([`super::sides::verbs`]).
    jobs: usize,
}

fn options(args: &[String]) -> Result<Options, String> {
    let mut opts = Options {
        dir: crate::tree::workspace_root(),
        main_ref: "main".to_string(),
        host_only: false,
        related: false,
        whole: false,
        fresh: false,
        dry_run: false,
        keep_going: false,
        verbs: Vec::new(),
        jobs: crate::budget::default_jobs(),
    };
    let mut at = 0;
    while let Some(arg) = args.get(at) {
        match arg.as_str() {
            "--host-only" => opts.host_only = true,
            // The container answers for fonts and the oldest git, which
            // the change's own tests do not ask after.
            "--related" => {
                opts.related = true;
                opts.host_only = true;
            }
            // Stage 3 is asked for the whole picture, not the first red,
            // and asks every step again: what it is run for — a release, a
            // machine's own install — moves nothing a stamp's key holds.
            "--whole" => {
                opts.whole = true;
                opts.keep_going = true;
                opts.fresh = true;
            }
            "--keep-going" => opts.keep_going = true,
            "--fresh" => opts.fresh = true,
            "--dry-run" => opts.dry_run = true,
            "--dir" => {
                at += 1;
                opts.dir = std::path::PathBuf::from(args.get(at).ok_or("--dir needs a path")?);
            }
            "--main" => {
                at += 1;
                opts.main_ref = args.get(at).ok_or("--main needs a ref")?.clone();
            }
            "--verb" => {
                at += 1;
                opts.verbs
                    .push(args.get(at).ok_or("--verb needs a verify-ui line")?.clone());
            }
            "--jobs" => {
                at += 1;
                let value = args.get(at).ok_or("--jobs needs a count")?;
                opts.jobs = value
                    .parse::<usize>()
                    .ok()
                    .filter(|n| *n >= 1)
                    .ok_or_else(|| format!("--jobs takes a count of 1 or more; got {value:?}"))?;
            }
            other => {
                return Err(format!(
                    "unknown option {other:?} (gate takes --related, --host-only, --whole, \
                     --fresh, --keep-going, --dry-run, --dir <tree>, --main <ref>, \
                     --verb <line>…, --jobs <n>)"
                ));
            }
        }
        at += 1;
    }
    if opts.related && opts.whole {
        return Err(
            "--related narrows the verbs to the change and --whole reads no diff: ask for one"
                .to_string(),
        );
    }
    Ok(opts)
}

fn gate(args: &[String]) -> Result<(), String> {
    let opts = options(args)?;
    let mut spent = Spent::default();
    // waits(measured): the run's whole, for the record (`Spent::total`)
    let whole_run = std::time::Instant::now();
    // The tree's one gate, taken before the plan's seconds of reading. A
    // dry run runs nothing and holds nothing.
    let what = format!("gate {}", args.join(" "));
    // waits(measured): the phase's cost, for the record
    let at = std::time::Instant::now();
    let _sole = if opts.dry_run {
        None
    } else {
        Some(crate::lanes::sole(
            &running_note(&opts.dir),
            what.trim_end(),
        )?)
    };
    spent.sole = at.elapsed();
    let plan = plan::make(
        &opts.dir,
        &plan::Ask {
            main_ref: &opts.main_ref,
            host_only: opts.host_only,
            related: opts.related,
            whole: opts.whole,
            fresh: opts.fresh,
            extra_verbs: &opts.verbs,
        },
        &mut spent,
    )?;
    print!("{}", plan::describe(&plan, opts.dry_run));
    if opts.dry_run {
        // The plan's own cost, said but not kept: a record would name a
        // run that did not happen.
        spent.total = whole_run.elapsed();
        let head = short(&plan.head);
        let run = stood(&plan, what.trim_end(), &head, opts.jobs, false, "dry run");
        print!("{}", record::render(&run, &spent));
        return Ok(());
    }
    let outcome = execute(&plan, opts.jobs, false, opts.keep_going, &mut spent);
    spent.total = whole_run.elapsed();
    report(&plan, what.trim_end(), opts.jobs, false, &spent, &outcome);
    outcome?;
    // Green, and nothing else is running in this tree: where the sweep
    // belongs (反映前テストの機械化.md §世代の掃除).
    crate::sweep::at_a_tail(
        &plan.dir,
        &crate::sweep::Tail {
            whatever_the_key_says: opts.whole,
            the_volume_too: !opts.host_only,
            rank: crate::budget::Rank::Normal,
        },
    );
    Ok(())
}

/// A seat's one gate, held by a landing from its turn to its end
/// (`land::run`), and the seat it is the gate of: no gate starts there
/// between the landing's look and its own gate — the step out of the build
/// slot and the rebase come in between — and that gate runs in this seat,
/// under this hold ([`for_landing`]).
pub(crate) struct LandingGate {
    seat: PathBuf,
    /// How long the lock took to get, for the record of the landing's
    /// gate (`Spent::sole`).
    took: Duration,
    _sole: crate::lanes::Sole,
}

/// Takes `seat`'s one gate for a landing ([`LandingGate`]).
pub(crate) fn hold_for_landing(seat: &Path) -> Result<LandingGate, crate::lanes::Refused> {
    // waits(measured): the phase's cost, for the record
    let at = std::time::Instant::now();
    let sole = crate::lanes::sole(&running_note(seat), "land")?;
    Ok(LandingGate {
        seat: seat.to_path_buf(),
        took: at.elapsed(),
        _sole: sole,
    })
}

/// The gate for `land`: the held seat's tree, both sides, the registered
/// lines. Green is a stamped commit, whose own text every step passed over
/// ([`super::drift`]).
pub(crate) fn for_landing(held: &LandingGate, main_ref: &str) -> Result<(), String> {
    let mut spent = Spent {
        sole: held.took,
        ..Spent::default()
    };
    // waits(measured): the run's whole, for the record (`Spent::total`)
    let whole_run = std::time::Instant::now();
    let seat = held.seat.as_path();
    let plan = plan::make(
        seat,
        &plan::Ask {
            main_ref,
            host_only: false,
            related: false,
            whole: false,
            fresh: false,
            extra_verbs: &[],
        },
        &mut spent,
    )?;
    print!("{}", plan::describe(&plan, false));
    let jobs = crate::budget::default_jobs();
    // A landing's red leaves main where it was whatever else would pass,
    // so the first one is the answer.
    let outcome = execute(&plan, jobs, true, false, &mut spent);
    spent.total = whole_run.elapsed();
    report(&plan, "land's gate", jobs, true, &spent, &outcome);
    outcome
}

/// What the plan chose, counted for the record.
fn stood<'a>(
    plan: &'a Plan,
    what: &'a str,
    head: &'a str,
    jobs: usize,
    landing: bool,
    outcome: &'a str,
) -> record::Run<'a> {
    let counted = |kept: fn(&Required) -> bool| plan.required.iter().filter(|r| kept(r)).count();
    record::Run {
        what,
        head,
        jobs,
        landing,
        changed: plan.changed.len(),
        reach: plan.reach.len(),
        steps: (
            counted(|r| r.step.always),
            counted(|r| r.cached),
            counted(|r| !r.step.always && !r.cached),
        ),
        verbs: (
            counted(|r| r.step.id.starts_with("verify")),
            counted(|r| r.step.id.starts_with("verify") && !r.cached),
            plan.verbs_left,
        ),
        outcome,
    }
}

/// The run's block, said and kept ([`record`]), for a red run as much as
/// a green one.
fn report(
    plan: &Plan,
    what: &str,
    jobs: usize,
    landing: bool,
    spent: &Spent,
    outcome: &Result<(), String>,
) {
    let head = short(&plan.head);
    let run = stood(
        plan,
        what,
        &head,
        jobs,
        landing,
        if outcome.is_ok() { "PASS" } else { "FAIL" },
    );
    print!("{}", record::render(&run, spent));
    record::keep(&plan.dir, &run, spent);
}

pub(super) fn short(sha: &str) -> String {
    sha.chars().take(10).collect()
}

/// Where a tree's running gate leaves its note (`lanes::sole`): under
/// `target/`, so the note is no uncommitted change for the gate to refuse.
fn running_note(dir: &Path) -> std::path::PathBuf {
    dir.join("target").join("gate-running")
}

/// Whether a gate is running in the tree at `dir` now (`lanes::held`).
pub(crate) fn running_in(dir: &Path) -> Result<bool, String> {
    crate::lanes::held(&running_note(dir))
}
