//! A confirmed control's drop told (`HoldDriver.spoilTold`) on a clock the
//! scene steps by hand ([`SCENE`], `presses::clock`): a drop is told for
//! `tipReadMs` from its own moment, a second drop renewing the time, and
//! the deadline comes at the time stepped to — never sooner, and never
//! later for a busy machine. `tst_holdlatch` keeps the real timer's
//! telling going on its own.

use std::sync::OnceLock;

use super::child::{Said, run_scene, trace_in};

/// The scene the child runs, under `tests/presses`.
const SCENE: &str = "HoldTelling.qml";

fn said() -> &'static Said {
    static SAID: OnceLock<Said> = OnceLock::new();
    SAID.get_or_init(|| run_scene(SCENE))
}

/// Whether the drop was still told at each step of the case.
fn trace(case: &str) -> &'static str {
    trace_in(said(), case).unwrap_or_else(|why| panic!("{why}"))
}

#[test]
fn a_drop_is_told_for_the_tip_read_time_and_no_longer() {
    assert_eq!(trace("one-drop"), "drop[true] before[true] at[false]");
}

/// The second drop came half way through the first's telling: the first's
/// time passes with the second still told, which goes at its own time.
#[test]
fn a_second_drop_is_told_for_its_own_whole_time() {
    assert_eq!(
        trace("second-drop"),
        "drop[true] again[true] first[true] before[true] second[false]"
    );
}
