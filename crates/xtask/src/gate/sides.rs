//! The always-steps beside each other, then both sides of a run at once,
//! and within a side three groups side by side: the checks, the built app
//! with its block of verbs, and the steps beside both.

use std::path::Path;
use std::time::Duration;

use super::Ground;
use super::drift;
use super::halt::Halt;
use super::plan::{Plan, Required, Side};
use super::record::{self, Spent, Waited};
use super::runner::{self, app_did_not_build, linux_runner};
use super::stamp::Store;
use super::step::{Ran, log_of, run_one};

/// Both sides at once, each on a thread of its own ([`side`]) and every
/// unit of both out of the machine's one budget: what came back red.
///
/// The always-steps go first, ahead of both sides ([`always_steps`]): a
/// red among them is what a person fixes first, and the fix would take away
/// the greens a side started beside them had spent minutes on. The tree is
/// asked behind them ([`tree_moved`]), for a side started over one that is no
/// longer the commit's could not earn the commit's stamp either.
#[expect(
    clippy::too_many_arguments,
    reason = "the run's own pieces, each read by both sides"
)]
pub(super) fn run_sides(
    plan: &Plan,
    store: &Store,
    logs: &Path,
    runner: Option<&Path>,
    jobs: usize,
    landing: bool,
    halt: &Halt,
    spent: &mut Spent,
) -> Result<Vec<String>, String> {
    let host: Vec<&Required> = plan
        .required
        .iter()
        .filter(|r| r.step.side == Side::Host)
        .collect();
    let linux: Vec<&Required> = plan
        .required
        .iter()
        .filter(|r| r.step.side == Side::Linux)
        .collect();
    // The budget is the machine's, shared by every seat (`budget`). `jobs`
    // above the machine's count widens the pool; below it, it narrows only
    // this gate's share.
    let count = jobs.max(crate::budget::default_jobs());
    let pool = crate::budget::Pool::of(&plan.dir, count)?;
    let seat = crate::budget::seat_of(&plan.dir);
    // waits(measured): the sides' wall clock, said when both are in
    let started = std::time::Instant::now();
    println!(
        "gate: verbs {jobs} at a time per side, every unit of both sides out of the machine's \
         one budget of {}{}; a side's checks, its verbs and what reads no build directory run beside each other",
        crate::budget::demand(count),
        if landing {
            " (a landing's units go ahead of the other gates')"
        } else {
            ""
        }
    );
    let host_waited = Waited::default();
    let linux_waited = Waited::default();
    // This run's own name, for what a red step leaves behind
    // (`evidence`), spelled as the record's (`record::keep`).
    let run = format!(
        "{}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs()),
        std::process::id()
    );
    let host_ground = Ground {
        name: "host",
        dir: &plan.dir,
        head: &plan.head,
        store,
        logs,
        runner,
        copy: None,
        container: None,
        run: &run,
        waited: &host_waited,
        since: started,
        pool: &pool,
        seat: &seat,
        rank: rank(landing),
        fresh: plan.fresh,
        halt,
    };
    let linux_ground = Ground {
        name: "linux",
        waited: &linux_waited,
        ..host_ground
    };
    let always = host.iter().take_while(|r| r.step.always).count();
    let mut failures = always_steps(&host_ground, &host[..always]);
    if failures.is_empty() {
        failures.extend(tree_moved(&host_ground));
    }
    failures.extend(std::thread::scope(|scope| {
        let host = scope.spawn(|| side(&host_ground, &host, always, jobs));
        // The container's preparation is on this side, not ahead of both,
        // so the host side starts now (`runner::linux_runner`).
        let linux = scope.spawn(|| linux_side(&linux_ground, &linux, jobs));
        let mut failures = Vec::new();
        for handle in [host, linux] {
            match handle.join() {
                Ok(mut side_failures) => failures.append(&mut side_failures),
                Err(_) => failures.push("a side panicked".to_string()),
            }
        }
        failures
    }));
    if let Some(said) = halt.said(landing) {
        println!("{said}");
    }
    let secs = started.elapsed().as_secs();
    println!("gate: {}m{:02}s wall clock", secs / 60, secs % 60);
    spent.host_budget = host_waited.read();
    spent.linux_budget = linux_waited.read();
    spent.longest = Waited::longest_of([&host_waited, &linux_waited]);
    spent.ledger = record::ledger([("host", &host_waited), ("linux", &linux_waited)]);
    // The ledger against the plan (`record::Waited::unaccounted`): a red
    // for the gate, because it is the gate's own books.
    for (name, waited, steps) in [
        ("host", &host_waited, &host),
        ("linux", &linux_waited, &linux),
    ] {
        let planned: Vec<String> = steps.iter().map(|r| r.step.id.clone()).collect();
        for note in waited.unaccounted(&planned) {
            failures.push(format!("the {name} side's ledger {note}"));
        }
    }
    Ok(failures)
}

/// The always-steps, all at once, so they take as long as the longest: none
/// builds, and the only files of the tree any of them writes — `structure`'s
/// files of pins, where a count under them came down — no other reads. A red
/// among them raises the halt whatever was asked: the ones still running are
/// ended, and every step of both sides is filed at its own door ([`run_one`]).
/// What came back red is in the plan's order.
fn always_steps(ground: &Ground<'_>, steps: &[&Required]) -> Vec<String> {
    std::thread::scope(|scope| {
        let running: Vec<_> = steps
            .iter()
            .enumerate()
            .map(|(index, required)| scope.spawn(move || run_one(ground, index, required, false)))
            .collect();
        running
            .into_iter()
            .filter_map(|step| match step.join() {
                Ok(ran) => ran.err(),
                Err(_) => Some("an always-step panicked".to_string()),
            })
            .collect()
    })
}

/// The line for a tree that is no longer the commit's once the always-steps
/// passed over it, or `None` while it is ([`drift`]): `structure` passes and
/// leaves its pins rewritten, and somebody may have edited meanwhile. It
/// raises the halt as a red among them does, so every step of both sides is
/// filed at its own door and the next run owes it.
fn tree_moved(ground: &Ground<'_>) -> Option<String> {
    let why = match drift::paths(ground.dir, ground.head) {
        Ok(moved) if moved.is_empty() => return None,
        Ok(moved) => format!(
            "the tree is no longer the commit's, so neither side was started — commit what moved \
             (`structure` rewrites its pins where a count came down), or take an edit back, \
             and gate again: {}",
            drift::named(&moved)
        ),
        Err(why) => why,
    };
    ground
        .halt
        .red("the tree, as the always-steps left it", true);
    Some(why)
}

/// The Linux side: its container and the task runner copy in it made
/// ready ([`runner::linux_runner`]), then its steps ([`side`]), then the
/// container taken down.
fn linux_side(ground: &Ground<'_>, steps: &[&Required], jobs: usize) -> Vec<String> {
    // A run already stopped has nothing to bring a container up for.
    if ground.halt.raised() {
        return side(ground, steps, 0, jobs);
    }
    // Named before the preparation, so that it is taken down
    // after the side however the preparation went
    // (`runner::container_expected`).
    let container = runner::container_expected(ground, steps);
    let failures = match linux_runner(ground, steps) {
        // The container is there for the verbs exactly when the
        // preparation that starts it came back with the copy.
        Ok(copy) => {
            let container = copy.as_ref().and(container.as_deref());
            let ground = Ground {
                copy: copy.as_deref(),
                container,
                ..*ground
            };
            let steps = || side(&ground, steps, 0, jobs);
            if container.is_some() {
                crate::linux::container::kept_up(ground.dir, steps)
            } else {
                steps()
            }
        }
        // A red of the side's own, ahead of all its steps: none of them
        // was reached.
        Err(why) => {
            ground.halt.red("the container's task runner", false);
            not_run(ground, steps.iter().map(|r| r.step.id.clone()));
            vec![why]
        }
    };
    if let Some(name) = &container {
        runner::dismiss_container(ground, name);
    }
    failures
}

pub(super) fn rank(landing: bool) -> crate::budget::Rank {
    if landing {
        crate::budget::Rank::Landing
    } else {
        crate::budget::Rank::Normal
    }
}

/// One side's steps from `from` on (the always-steps before it ran ahead
/// of both sides in [`run_sides`]), as three groups that share no build
/// directory and so run beside each other: the checks ([`in_order`]) over
/// cargo's directories, the built app ([`against_the_build`]), which alone
/// reads the release the first verb builds, and the steps that read neither
/// (`Step::beside`), each a chain of its own ([`in_order`]). Beside each
/// other they slow each other, and the side still ends sooner than as a
/// sum (internal-docs/反映前テストの機械化.md §実測).
fn side(ground: &Ground<'_>, steps: &[&Required], from: usize, jobs: usize) -> Vec<String> {
    let (built, rest): (Vec<_>, Vec<_>) = (from..steps.len())
        .map(|i| (i, steps[i]))
        .partition(|(_, r): &(usize, &Required)| r.step.release);
    let (beside, checks): (Vec<_>, Vec<_>) = rest
        .into_iter()
        .partition(|(_, r): &(usize, &Required)| r.step.beside);
    std::thread::scope(|scope| {
        let checks = scope.spawn(|| in_order(ground, &checks));
        let beside = scope.spawn(|| in_order(ground, &beside));
        let built = scope.spawn(|| against_the_build(ground, &built, jobs));
        let mut failures = Vec::new();
        for handle in [checks, beside, built] {
            match handle.join() {
                Ok(mut group) => failures.append(&mut group),
                Err(_) => failures.push(format!("a group of the {} side panicked", ground.name)),
            }
        }
        failures
    })
}

/// A chain — the checks group, the steps beside both chains, or what the
/// built-app group runs after its block — one at a time, stopping at the
/// first red.
fn in_order(ground: &Ground<'_>, steps: &[(usize, &Required)]) -> Vec<String> {
    for (n, (index, required)) in steps.iter().enumerate() {
        if let Err(why) = run_one(ground, *index, required, false) {
            not_run(
                ground,
                steps[n + 1..].iter().map(|(_, r)| r.step.id.clone()),
            );
            return vec![why];
        }
    }
    Vec::new()
}

/// The steps a side stopped short of, filed as `not-run` rows: a step the
/// run did not reach is not one the ledger lost
/// (`record::Waited::unaccounted`).
fn not_run(ground: &Ground<'_>, ids: impl IntoIterator<Item = String>) {
    for id in ids {
        ground.waited.filed(record::Row {
            id,
            weight: 0,
            outcome: "not-run",
            waited: Duration::ZERO,
            from_start: ground.since.elapsed(),
            ran: Duration::ZERO,
            spent: String::new(),
        });
    }
}

/// The built-app group: every step that builds and drives the app as one
/// block ([`verbs`]), wherever the plan puts it, then the steps that only
/// read what the block built (`bare`) as a chain ([`in_order`]). Cut by a
/// step between them, the block would be two, and the first uncached step
/// of the second would build the release again. After a block with a red
/// in it the chain is not run: `bare` after a red verb would be reading a
/// build the verbs have already answered for.
fn against_the_build(
    ground: &Ground<'_>,
    steps: &[(usize, &Required)],
    jobs: usize,
) -> Vec<String> {
    let (block, after): (Vec<_>, Vec<_>) =
        steps.iter().copied().partition(|(_, r)| r.step.builds_app);
    let failures = verbs(ground, &block, jobs);
    if !failures.is_empty() {
        not_run(ground, after.iter().map(|(_, r)| r.step.id.clone()));
        return failures;
    }
    in_order(ground, &after)
}

/// One side's verbs: the first uncached one runs alone and builds the
/// release, the rest reuse that build `jobs` at a time. The checks that
/// drive verbs of their own (`wedge-check`, `shot-check`, `records-check`) stand in the
/// block behind the lines and take `--no-build` as a line does. A red verb stops
/// the run — under `--keep-going` none of the others: every green is
/// stamped, so the run after the fix owes the reds alone.
///
/// Every verb takes a ticket out of the machine's budget ([`run_one`]),
/// the building one included.
///
/// A building verb that went red because the app did not build ends the
/// block even under `--keep-going`: the next one would build the same
/// sources to the same error.
fn verbs(ground: &Ground<'_>, block: &[(usize, &Required)], jobs: usize) -> Vec<String> {
    let name = ground.name;
    // Cached verbs through the same door as every other unit
    // ([`run_one`]), so each files its row.
    for (index, required) in block.iter().filter(|(_, r)| r.cached) {
        let _ = run_one(ground, *index, required, false);
    }
    // What the side had waited before this block, so that the line below
    // says the wait of the block's own time.
    let before = ground.waited.read();
    let mut queue = block.iter().filter(|(_, r)| !r.cached);
    let mut failures = Vec::new();
    // Alone until one is green: a red first verb may have left no build
    // for the others to reuse.
    let mut built = false;
    while !built {
        let Some((index, required)) = queue.next() else {
            return failures;
        };
        match run_one(ground, *index, required, false) {
            // Only a verb that actually ran here has left a release for
            // the others to reuse: one a stamp another tree wrote answered
            // for built nothing here, and the rest would be handed
            // `--no-build` against a binary older than the sources. A
            // halted one built nothing either.
            Ok(Ran::Step) => built = true,
            Ok(Ran::Stamped | Ran::Halted) => continue,
            Err(why) => {
                failures.push(why);
                if app_did_not_build(&log_of(ground, *index)) {
                    let left: Vec<String> = queue.map(|(_, r)| r.step.id.clone()).collect();
                    println!(
                        "[{name}] the app did not build — {} verb(s) not run",
                        left.len()
                    );
                    failures.push(format!(
                        "{} verb(s) not run: the app did not build",
                        left.len()
                    ));
                    not_run(ground, left);
                    return failures;
                }
            }
        }
    }
    let rest: Vec<&(usize, &Required)> = queue.collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let failed = std::sync::Mutex::new(failures);
    std::thread::scope(|scope| {
        for _ in 0..jobs.max(1).min(rest.len()) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some((index, required)) = rest.get(i) else {
                        break;
                    };
                    if let Err(why) = run_one(ground, *index, required, true) {
                        failed
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner())
                            .push(why);
                    }
                }
            });
        }
    });
    let after = ground.waited.read();
    let (units, in_all) = (after.0 - before.0, after.1 - before.1);
    if units > 0 {
        println!(
            "[{name}] budget: {units} unit(s) waited for room while the verbs ran ({} in all)",
            crate::seats::format_age(Some(in_all))
        );
    }
    failed
        .into_inner()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
