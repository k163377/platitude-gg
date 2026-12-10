//! What Qt Gui itself does with two presses through the window system's
//! road — its own double-click event, the order a `MouseArea` is told
//! things in, the modifiers a double-click and a `TapHandler`'s taps carry
//! — and the graph's column boundaries under its double-click, on
//! [`SCENE`]. QML's `TestCase` sends a double-click event of its own
//! (`mouseDoubleClickSequence`), whatever Qt Gui would make of the presses.

use std::sync::OnceLock;

use super::child::{Said, run_scene, trace_in};

/// The scene the child runs, under `tests/presses`.
const SCENE: &str = "DoublePresses.qml";

fn said() -> &'static Said {
    static SAID: OnceLock<Said> = OnceLock::new();
    SAID.get_or_init(|| run_scene(SCENE))
}

/// What was heard in `case`, in order.
fn trace(case: &str) -> &'static str {
    trace_in(said(), case).unwrap_or_else(|why| panic!("{why}"))
}

/// The second click of a double-click arrives as a press, never as a click:
/// a row's guard against selecting again sits on the press path
/// (`ReclickGesture.click`). Qt Gui pairs presses strictly inside its
/// interval, press to press, however long the first was held.
#[test]
fn the_second_click_of_a_double_arrives_as_a_press_and_never_as_a_click() {
    assert_eq!(trace("area-double"), "press click press double");
    assert_eq!(trace("area-first-held"), "press click press double");
    assert_eq!(trace("area-edge"), "press click press click");
    assert_eq!(trace("area-apart"), "press click press click");
}

/// An area is handed the double whatever was held, the modifiers riding
/// along: a surface whose double-click writes reads them itself
/// (`GraphRowDelegate.doubleClick`).
#[test]
fn an_area_is_handed_the_double_whatever_was_held() {
    assert_eq!(
        trace("area-ctrl-double"),
        "press+ctrl click+ctrl press+ctrl double+ctrl"
    );
}

/// A `TapHandler`'s point carries the modifier its press was made with, on
/// a single tap and a double alike (`RefListPopup`'s rows read it). Its
/// double-tap is counted release to release: a second press held past the
/// interval makes two single taps.
#[test]
fn a_tap_handler_reports_the_modifier_and_counts_releases() {
    assert_eq!(trace("tap-ctrl"), "single+ctrl");
    assert_eq!(trace("tap-double"), "single doubleTap");
    assert_eq!(trace("tap-ctrl-double"), "single+ctrl doubleTap+ctrl");
    assert_eq!(trace("tap-second-held"), "single single");
}

/// A double-click on a graph boundary lays the column left of it out at a
/// first launch's width; a tremor before letting go of its second press
/// drags nothing; two presses at or past the interval are no double.
#[test]
fn a_double_click_on_a_graph_boundary_lays_its_column_out_again() {
    assert_eq!(
        trace("label-double"),
        "labelDoubled labels[launch] lanes[moved]"
    );
    assert_eq!(
        trace("label-double-tremor"),
        "labelDoubled labels[launch] lanes[moved]"
    );
    assert_eq!(trace("label-apart"), " labels[moved] lanes[moved]");
    assert_eq!(
        trace("graph-double"),
        "graphDoubled labels[moved] lanes[launch]"
    );
    assert_eq!(trace("graph-edge"), " labels[moved] lanes[moved]");
}
