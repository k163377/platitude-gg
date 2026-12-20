//! A run's first red stops it (`gate::halt`): what was still running is
//! ended, what had not started is not, and each is filed as `halted`, so
//! the next run owes them again.

use crate::support::{ALWAYS, Sandbox, set, without_always};

/// The Linux step holds until the halt reaches it (`PGGDEV_GATE_FAKE_HOLD` —
/// faked steps otherwise end as they start), and the host's red waits for
/// it to start (`PGGDEV_GATE_FAKE_FAIL_AFTER`): what is checked is a running
/// step, never one the halt met at its door.
#[test]
fn the_first_red_ends_what_the_other_side_is_running() {
    let sb = Sandbox::new("halt-running");
    sb.write_refs(&sb.seat, 51);
    sb.commit_all(&sb.seat, "feat(core): fifty-one", &[]);
    let (ok, text) = sb.gate(
        &sb.seat,
        &[],
        &[
            ("PGGDEV_GATE_FAKE_FAIL", "test platitude-core 1"),
            ("PGGDEV_GATE_FAKE_HOLD", "test platitude-core 1 linux"),
            ("PGGDEV_GATE_FAKE_FAIL_AFTER", "test platitude-core 1 linux"),
        ],
    );
    assert!(!ok, "{text}");
    let ledger = sb.ledger(&sb.seat);
    assert!(
        ledger
            .iter()
            .any(|(_, id, outcome)| id == "test platitude-core 1" && outcome == "FAIL"),
        "{ledger:?}"
    );
    assert!(
        ledger.iter().any(|(side, id, outcome)| side == "linux"
            && id == "test platitude-core 1 linux"
            && outcome == "halted"),
        "the held step was ended, not failed and not passed: {ledger:?}"
    );
    // The red waited for the held step to start, so its row says a start
    // before the red's end — each of the three cut to whole milliseconds.
    let (held, _) = sb.ledger_times(&sb.seat, "test platitude-core 1 linux");
    let (red, ran) = sb.ledger_times(&sb.seat, "test platitude-core 1");
    assert!(
        held <= red + ran + 2,
        "the held step started at {held} ms and the red ended at {} ms",
        red + ran
    );
    let plan = sb.gate_ok(&sb.seat, &["--dry-run"]);
    assert!(
        plan.contains(&format!("steps ({}):", ledger.len())),
        "every planned step has a row: {ledger:?}\n{plan}"
    );
    let first = sb.ran();
    assert!(
        first.contains("test platitude-core 1 linux"),
        "the held step had started before the red: {first:?}"
    );
    sb.gate_ok(&sb.seat, &[]);
    let again = sb.ran();
    assert!(again.contains("test platitude-core 1 linux"), "{again:?}");
}

/// Under `--keep-going` too: the always-step held beside the red one is
/// ended, and each Linux step has a row saying it was not started.
#[test]
fn a_red_always_step_ends_the_others_and_starts_neither_side() {
    let sb = Sandbox::new("halt-always");
    sb.write_refs(&sb.seat, 52);
    sb.commit_all(&sb.seat, "feat(core): fifty-two", &[]);
    let (ok, text) = sb.gate(
        &sb.seat,
        &["--keep-going"],
        &[
            ("PGGDEV_GATE_FAKE_FAIL", "fmt"),
            ("PGGDEV_GATE_FAKE_HOLD", "structure"),
            ("PGGDEV_GATE_FAKE_FAIL_AFTER", "structure"),
        ],
    );
    assert!(!ok, "{text}");
    let ran = sb.ran();
    assert!(
        ran.iter().all(|id| ALWAYS.contains(&id.as_str())),
        "nothing past the always-steps ran: {ran:?}"
    );
    let ledger = sb.ledger(&sb.seat);
    assert!(
        ledger
            .iter()
            .any(|(_, id, outcome)| id == "fmt" && outcome == "FAIL"),
        "{ledger:?}"
    );
    assert!(
        ledger
            .iter()
            .any(|(_, id, outcome)| id == "structure" && outcome == "halted"),
        "{ledger:?}"
    );
    neither_side_started(&ledger);
}

/// An always-step that passes and leaves the tree changed — `structure`,
/// lowering its baseline to a file that shrank — stops the run as a red one
/// does: no stamp of the commit can follow. Committed, the next run owes
/// what this one kept from running.
#[test]
fn a_tree_the_always_steps_changed_starts_neither_side() {
    let sb = Sandbox::new("halt-moved");
    sb.write_refs(&sb.seat, 53);
    sb.commit_all(&sb.seat, "feat(core): fifty-three", &[]);
    let lowered = "crates/xtask/structure-baseline.txt";
    let (ok, text) = sb.gate(
        &sb.seat,
        &["--keep-going"],
        &[("PGGDEV_GATE_FAKE_EDIT", &format!("structure={lowered}"))],
    );
    assert!(!ok && text.contains(lowered), "the file is named: {text}");
    assert_eq!(sb.ran(), set(&ALWAYS), "{text}");
    let ledger = sb.ledger(&sb.seat);
    assert!(
        ledger
            .iter()
            .filter(|(_, id, _)| ALWAYS.contains(&id.as_str()))
            .all(|(_, _, outcome)| outcome == "ran"),
        "the always-steps themselves passed: {ledger:?}"
    );
    neither_side_started(&ledger);

    sb.commit_all(&sb.seat, "chore(xtask): the baseline, lowered", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let owed = without_always(&sb.ran());
    assert!(owed.contains("test platitude-core 1"), "{owed:?}");
    sb.git_ok(&sb.repo, &["merge", "--ff-only", "worktree-a"]);
}

/// Every step past the always-steps has a row saying it was kept from
/// running, the Linux side's among them.
fn neither_side_started(ledger: &[(String, String, String)]) {
    let sides: Vec<_> = ledger
        .iter()
        .filter(|(_, id, _)| !ALWAYS.contains(&id.as_str()))
        .collect();
    assert!(
        sides.iter().any(|(side, _, _)| side == "linux"),
        "the plan owed the Linux side: {ledger:?}"
    );
    assert!(
        sides
            .iter()
            .all(|(_, _, outcome)| outcome == "halted" || outcome == "cached"),
        "{sides:?}"
    );
}
