//! Parts built in the background (an asynchronous incubation, as a list
//! builds its rows past its edge), the slice ending where the scene's build
//! says ([`SCENE`], `builds::SteppedBuilds`) and Qt's queued calls run in
//! the gap or not as the case says. Each case says the state the part was
//! in in the gap — what the build has to pass through for the case to mean
//! anything — and what it came to.

use std::sync::OnceLock;

use super::child::{Said, run_scene_building, trace_in};

/// The scene the child runs, under `tests/presses`.
const SCENE: &str = "BackgroundBuilds.qml";

fn said() -> &'static Said {
    static SAID: OnceLock<Said> = OnceLock::new();
    SAID.get_or_init(|| run_scene_building(SCENE))
}

fn trace(case: &str) -> &'static str {
    trace_in(said(), case).unwrap_or_else(|why| panic!("{why}"))
}

/// The gap a mark's row is cut in: in the window, its sizes not in — the
/// bindable width and height go in after every other binding.
const MARK_GAP: &str = "gap[left=1 loading=true window=true width=0]";
/// Built whole and hidden, nothing painted yet.
const MARK_BUILT: &str = "built[left=0 ready=true width=16 inked=false]";
/// Shown: the mark on screen, painted.
const MARK_SHOWN: &str = "shown[ink=#ff0000 inked=true]";

/// Qt's first ask spent in the gap, on a canvas with no size; its size
/// arrives on a hidden seat, which asks nothing. Shown, the mark draws
/// itself (`InkCanvas.onVisibleChanged`).
#[test]
fn a_mark_whose_first_ask_was_spent_in_the_gap_is_on_screen_once_shown() {
    assert_eq!(
        trace("mark-ask-in-gap"),
        format!("{MARK_GAP} {MARK_BUILT} {MARK_SHOWN}")
    );
}

/// The other order the product's build makes: the ask after the sizes.
#[test]
fn a_mark_asked_after_its_sizes_is_on_screen_once_shown() {
    assert_eq!(
        trace("mark-ask-after-build"),
        format!("{MARK_GAP} {MARK_BUILT} {MARK_SHOWN}")
    );
}

/// The graph's chip, its cloud cut in the gap with no size: the row gains a
/// branch on a remote, and the chip reads as one built at once, pixel for
/// pixel.
#[test]
fn a_chip_built_in_the_background_shows_the_cloud_its_row_gains() {
    assert_eq!(
        trace("chip-ask-in-gap"),
        "gap[left=1 cloud=true width=0] built[left=0 cell=true] gained[widths=true apart=0 inked=true]"
    );
}

/// A line cut with its pieces counted and none built: each takes its width
/// once built (`CodeLine`'s `built`, which a binding hears grow).
#[test]
fn a_line_built_in_the_background_sizes_its_pieces() {
    assert_eq!(
        trace("line-pieces"),
        "gap[left=1 text=true pieces=4 origin=false] built[left=0 origin=true cutting=false]"
    );
}
