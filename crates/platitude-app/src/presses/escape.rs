//! One Escape held down (`held_escape`), on [`SCENE`]: it is one press,
//! which takes down the one thing on top, whichever way that thing hears
//! it — a key handler, a `Shortcut`, a popup of Qt's. What stands under
//! that one waits for a press of its own.

use std::sync::OnceLock;

use super::child::{Said, run_scene, trace_in};

/// The scene the child runs, under `tests/presses`.
const SCENE: &str = "HeldEscape.qml";

fn said() -> &'static Said {
    static SAID: OnceLock<Said> = OnceLock::new();
    SAID.get_or_init(|| run_scene(SCENE))
}

/// What the held key did until it came up, and what a press of its own did
/// after it, in order.
fn trace(case: &str) -> &'static str {
    trace_in(said(), case).unwrap_or_else(|why| panic!("{why}"))
}

/// The page's own things go one a press.
#[test]
fn a_held_escape_takes_one_thing_off_the_page() {
    assert_eq!(trace("page"), "held[diff] fresh[panel]");
}

/// A way out that asks before it drops an edit is not answered by the key
/// that asked.
#[test]
fn a_held_escape_does_not_answer_what_it_asked() {
    assert_eq!(trace("screen"), "held[asked] fresh[dropped]");
}

/// The key that closed a box's menu leaves what is written in the box.
#[test]
fn a_held_escape_closes_a_boxs_menu_and_not_the_box() {
    assert_eq!(trace("box"), "held[menu] fresh[left]");
}
