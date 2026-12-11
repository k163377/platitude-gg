//! The split bar's double-click (`SplitHandleBar`) under real presses, on
//! [`SCENE`] — a real `SplitView` of `SplitHandleBar`s under the
//! `SplitBarWatch` that hands a bar the time of the press that took it.

use std::sync::OnceLock;

use super::child::{Said, run_scene, trace_in};

/// The scene the child runs, under `tests/presses`.
const SCENE: &str = "SplitPresses.qml";

/// The child's run, once for every test here.
fn said() -> &'static Said {
    static SAID: OnceLock<Said> = OnceLock::new();
    SAID.get_or_init(|| run_scene(SCENE))
}

/// What the bar raised at each step of `case`, and whether the bar ended
/// where it began.
fn trace(case: &str) -> &'static str {
    trace_in(said(), case).unwrap_or_else(|why| panic!("{why}"))
}

/// Two presses, each let go, on one bar.
const TWO: &str = "press[held] release[let go] press[held] release[let go]";
/// The same, a double: raised once, as the second press lets go and after
/// the bar says it is let go.
const DOUBLE: &str = "press[held] release[let go] press[held] release[let go doubled]";

#[test]
fn one_press_is_no_double() {
    assert_eq!(trace("one"), "press[held] release[let go] still");
}

#[test]
fn two_presses_made_inside_the_window_are_a_double_once_the_second_lets_go() {
    assert_eq!(trace("near"), format!("{DOUBLE} still"));
}

/// A frozen window deals two presses together however far apart they were
/// made: the time read is the one they were made at.
#[test]
fn presses_made_apart_but_dealt_together_are_no_double() {
    assert_eq!(trace("far"), format!("{TWO} still"));
}

/// A second press dealt past the window, made inside it, is still the
/// second of a double.
#[test]
fn a_second_press_dealt_late_is_still_a_double() {
    assert_eq!(
        trace("late"),
        "press[held] release[let go] hold[] press[held] release[let go doubled] still"
    );
}

/// Press to press, the platform's interval itself included.
#[test]
fn the_window_runs_its_whole_length_and_no_further() {
    assert_eq!(trace("edge"), format!("{DOUBLE} still"));
    assert_eq!(trace("past"), format!("{TWO} still"));
}

/// The window system's clock is 32 bits of milliseconds on Windows and X11,
/// and comes round to 0: the time between two presses runs across it.
#[test]
fn the_window_runs_across_the_clock_coming_round() {
    assert_eq!(trace("round-near"), format!("{DOUBLE} still"));
    assert_eq!(trace("round-far"), format!("{TWO} still"));
}

/// A finger held down elsewhere is the point the window's watcher follows,
/// and it hears no mouse press while it does: a press whose time was not
/// heard is half of no double, however far apart the presses were made —
/// as close as a double's, too.
#[test]
fn presses_whose_time_went_unheard_are_no_double() {
    assert_eq!(trace("finger"), format!("touch[] {TWO} lift[] still"));
    assert_eq!(trace("finger-near"), format!("touch[] {TWO} lift[] still"));
}

/// The split moves the bar with any tremor of the hand; past the platform's
/// double-click distance, on either press, the press was a drag.
#[test]
fn a_drag_on_either_press_is_no_double_and_a_tremor_is() {
    assert_eq!(
        trace("drag-first"),
        "press[held] drag[] release[let go] press[held] release[let go] moved"
    );
    assert_eq!(
        trace("drag-second"),
        "press[held] release[let go] press[held] drag[] release[let go] moved"
    );
    assert_eq!(
        trace("tremor-first"),
        "press[held] drag[] release[let go] press[held] release[let go doubled] moved"
    );
    assert_eq!(
        trace("tremor-second"),
        "press[held] release[let go] press[held] drag[] release[let go doubled] moved"
    );
}

/// A double-click begun on a bar is the bar's: its second press carried off
/// the bar inside the double-click distance is still Qt Gui's pair of the
/// first, but closes no double-click on the parts there — a row beside the
/// bar takes it for a click of its own. Two presses off the bar close one.
#[test]
fn a_double_click_begun_on_a_bar_closes_none_off_it() {
    assert_eq!(
        trace("off-after"),
        "press[held] release[let go] off[pairs] release[] still"
    );
    assert_eq!(
        trace("off-twice"),
        "off[] release[] off[pairs closes] release[] still"
    );
}
