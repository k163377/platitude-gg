//! A confirmed control's count (`HoldDriver`) under real presses, on
//! [`SCENE`]: a toolbar button, a stopped operation's row, a question's
//! pill and a menu row, by the mouse, a finger and the keys. A count lapses
//! `holdResetMs` after the press counted last as the hand made it, whatever
//! the window deals together and whichever device made each press; a press
//! whose time cannot be compared starts over; one the idle timer gave up is
//! not brought back by a press dealt after it; a held key presses once; a
//! finger lifted between its taps keeps the count, and one carried off the
//! control calls it off as the mouse does — and back on, alike whether Qt
//! Quick dealt the move off alone at a frame or merged it with the lift,
//! off exactly where Qt Quick reads a point off a part, and before a key
//! pressed with the finger still down counts; a control laid out anew
//! under a still finger is not left by it; a pointer pressed elsewhere
//! between two presses starts it over, a key does not, unless it moves the
//! focus off a keyboard count. Every control stands still before a case's
//! first input.
//!
//! What the driver did and what the control did are heard apart and both
//! asserted: the driver answering, at what it stood aimed at
//! (`finished`), its floor (`landed`), the control's own answer — what its
//! owner runs — at what the control stood aimed at then (`acted`), its other
//! word of the completion (`told`), a plain control's click (`clicked`).

use std::sync::OnceLock;

use super::child::{Said, run_scene, trace_in};

/// The scene the child runs, under `tests/presses`.
const SCENE: &str = "HoldPresses.qml";

fn said() -> &'static Said {
    static SAID: OnceLock<Said> = OnceLock::new();
    SAID.get_or_init(|| run_scene(SCENE))
}

/// What the case said (the scene's header).
fn trace(case: &str) -> &'static str {
    trace_in(said(), case).unwrap_or_else(|why| panic!("{why}"))
}

/// The case's trace without the counts its presses found.
fn unseen(case: &str) -> String {
    let said = trace(case);
    match (said.find(" seen["), said.find(" count[")) {
        (Some(from), Some(to)) if from < to => format!("{}{}", &said[..from], &said[to..]),
        _ => said.to_string(),
    }
}

/// The counts the case's presses found, each as it came.
fn seen(case: &str) -> &'static str {
    let said = trace(case);
    let from = said.find("seen[").map_or(0, |at| at + "seen[".len());
    let to = said[from..].find(']').map_or(said.len(), |at| from + at);
    &said[from..to]
}

/// Whether the case's control tells its completion besides its answer: the
/// button's `landed`, the menu's note of the row pressed through.
fn tells(case: &str) -> bool {
    case.starts_with("button-") || case.starts_with("menu-")
}

/// Pressed through once, aimed at `target` — by the driver and by the
/// control alike —, its floor passed, back at rest with nothing down.
fn through_at(case: &str, target: &str) -> String {
    let told = u32::from(tells(case));
    format!(
        "finished[{target}] landed[1] acted[{target}] told[{told}] clicked[0] count[0] down[false]"
    )
}

/// Pressed through once, at the target the case set it on.
fn through(case: &str) -> String {
    through_at(case, case)
}

/// A plain control answered `times` presses, as it says one — a button its
/// own click, the others the answer their owner runs —, and `count` presses
/// stand since.
fn answered_plain(case: &str, times: usize, count: u32) -> String {
    let (acted, clicked) = if case.starts_with("button-") {
        (String::new(), times)
    } else {
        (vec![case; times].join(","), 0)
    };
    format!(
        "finished[] landed[0] acted[{acted}] told[0] clicked[{clicked}] count[{count}] down[false]"
    )
}

/// Nothing answered: `count` presses stand in a gesture still under way.
fn standing(count: u32) -> String {
    format!("finished[] landed[0] acted[] told[0] clicked[0] count[{count}] down[false]")
}

fn assert_through(cases: &[&str]) {
    for case in cases {
        assert_eq!(unseen(case), through(case), "{case}");
    }
}

fn assert_standing(cases: &[&str], count: u32) {
    for case in cases {
        assert_eq!(unseen(case), standing(count), "{case}");
    }
}

#[test]
fn presses_made_inside_the_reset_press_through_however_they_are_dealt() {
    assert_through(&[
        "button-mouse-2-inside",
        "button-mouse-3-inside",
        "button-key-2-inside",
        "button-touch-2-inside",
        "exit-mouse-2-inside",
        "ask-mouse-3-inside",
        "menu-mouse-2-inside",
    ]);
}

/// Dealt together, as a frozen window deals them, the last press made the
/// reset or more after the one before starts over: the reset itself is the
/// idle timer's own length, at which its turn would have come.
#[test]
fn a_press_made_the_reset_or_more_after_the_last_starts_over() {
    assert_standing(
        &[
            "button-mouse-2-edge",
            "button-mouse-2-past",
            "button-mouse-3-edge",
            "button-mouse-3-past",
            "button-key-2-edge",
            "button-key-2-past",
            "button-key-3-past",
            "button-touch-2-past",
            "exit-mouse-2-past",
            "exit-key-2-past",
            "ask-mouse-3-past",
            "ask-key-3-past",
            "exit-touch-2-past",
            "ask-touch-3-past",
            "menu-mouse-2-past",
            "menu-key-2-past",
        ],
        1,
    );
}

/// Each press counted renews the deadline: three presses a whole reset
/// apart end to end, each inside one of the press before it, press through.
#[test]
fn every_press_counted_renews_the_reset() {
    assert_through(&["button-mouse-3-renewed", "button-key-3-renewed"]);
}

/// The second press made past the first's reset starts over, and the third
/// made soon after it counts with it.
#[test]
fn a_count_that_started_over_counts_on_from_its_new_first_press() {
    assert_eq!(unseen("button-mouse-3-past-first"), standing(2));
}

/// A second press made inside the reset but dealt past it, before the idle
/// timer's turn came: made in time, it presses through.
#[test]
fn a_press_made_in_time_and_dealt_late_still_counts() {
    assert_through(&["button-mouse-2-late"]);
}

/// The idle timer gave the count up and slid the fill back: a press made
/// in time but dealt after that is a first press, whatever device made it.
#[test]
fn a_count_the_idle_timer_gave_up_is_not_brought_back() {
    for case in [
        "button-mouse-2-lapsed",
        "button-key-2-lapsed",
        "button-mouse-lapsed-key",
        "button-key-lapsed-touch",
    ] {
        assert_eq!(unseen(case), standing(1), "{case}");
        assert_eq!(seen(case), "0 0", "{case}");
    }
}

/// Every device's presses are stamped on the window system's one clock,
/// so a press of another device is timed against the press before it as
/// one of the same device is: inside the reset it counts on, at it or past
/// it it starts over. The count stood at the press before (`seen`): the
/// reset turned it, not the focus or the pointer leaving.
#[test]
fn presses_of_different_devices_are_timed_on_one_clock() {
    let pairs = [
        "mouse-key",
        "key-mouse",
        "mouse-touch",
        "touch-mouse",
        "key-touch",
        "touch-key",
    ];
    for pair in pairs {
        assert_through(&[format!("button-{pair}-inside").as_str()]);
        for edge in ["edge", "past"] {
            let case = format!("button-{pair}-{edge}");
            assert_eq!(unseen(&case), standing(1), "{case}");
            assert_eq!(seen(&case), "0 1", "{case}");
        }
    }
    assert_through(&[
        "button-mix-3-inside",
        "button-mix-3-between",
        "exit-key-mouse-inside",
        "exit-touch-mouse-inside",
        "menu-mouse-key-inside",
    ]);
    for (case, found) in [
        ("button-mix-3-past", "0 1 2"),
        ("button-mix-3-turned", "0 1 2"),
        ("exit-mouse-key-past", "0 1"),
        ("ask-mouse-key-past", "0 1 2"),
        ("ask-touch-key-past", "0 1 2"),
        ("menu-touch-key-past", "0 1"),
        ("menu-key-mouse-past", "0 1"),
    ] {
        assert_eq!(unseen(case), standing(1), "{case}");
        assert_eq!(seen(case), found, "{case}");
    }
}

/// A hand's press whose time cannot be read is a first press, and so is a
/// timed press after one: with nothing to compare, no count runs on.
#[test]
fn a_press_with_no_time_starts_over() {
    for case in [
        "button-mouse-none",
        "button-none-mouse",
        "button-none-none",
        "button-key-none",
        "button-touch-none",
    ] {
        assert_eq!(unseen(case), standing(1), "{case}");
        assert_eq!(seen(case), "0 1", "{case}");
    }
}

/// Automation's presses have no hand and no time: they run the control out,
/// alone or after a hand's press.
#[test]
fn a_run_with_no_hand_presses_through() {
    assert_through(&[
        "button-run",
        "button-mouse-run",
        "exit-run",
        "ask-run",
        "menu-key-run",
    ]);
}

/// A key held on a confirmed control presses it once, whatever its repeats
/// — repeated presses, with or without a release ahead of each — and
/// nothing under the control reads them: no count, no answer, nothing left
/// down. A fresh press after the key came up counts, and its own repeats do
/// not.
#[test]
fn a_held_key_presses_once() {
    for part in ["button", "exit", "ask", "menu"] {
        for key in ["space", "enter", "return"] {
            for held in ["held-2", "held-up-2", "held-up-3"] {
                let case = format!("{part}-{key}-{held}");
                assert_eq!(unseen(&case), standing(1), "{case}");
                assert_eq!(seen(&case), "0", "{case}");
            }
            let case = format!("{part}-{key}-fresh-2");
            assert_eq!(unseen(&case), through(&case), "{case}");
            assert_eq!(seen(&case), "0 1", "{case}");
        }
    }
}

/// A plain control answers a held key as before: a button as Qt Quick's own
/// buttons do — a click at each release, a repeat's included —, an exit
/// row once, at the key's first press, a question's pill once, as the key
/// comes back up. Another key presses nothing.
#[test]
fn a_held_key_on_a_plain_control_or_another_key_is_left_as_it_was() {
    let plain = |clicked| {
        format!("finished[] landed[0] acted[] told[0] clicked[{clicked}] count[0] down[false]")
    };
    assert_eq!(unseen("button-plain-space-held"), plain(1));
    assert_eq!(unseen("button-plain-space-held-up"), plain(3));
    for case in [
        "exit-plain-space-held",
        "ask-plain-space-held",
        "ask-plain-space-held-up",
    ] {
        assert_eq!(unseen(case), answered_plain(case, 1, 0), "{case}");
    }
    assert_eq!(unseen("button-a-held"), standing(0));
}

/// Aimed elsewhere part way, the presses so far go and the new target is
/// pressed through on presses of its own; so after the count lapsed. The
/// driver and the control both answer at the new target, never the old.
#[test]
fn a_control_aimed_elsewhere_answers_at_its_new_target_only() {
    for part in ["button", "exit", "ask", "menu"] {
        let found = if part == "ask" { "0 0 1 2" } else { "0 0 1" };
        for how in ["aimed-part-way", "aimed-after-lapse"] {
            let case = format!("{part}-{how}");
            assert_eq!(
                unseen(&case),
                through_at(&case, &format!("{case}:B")),
                "{case}"
            );
            assert_eq!(seen(&case), found, "{case}");
        }
    }
    assert_eq!(
        unseen("button-count-changed"),
        through("button-count-changed")
    );
    assert_eq!(seen("button-count-changed"), "0 0 1");
}

/// A press after the last one lands on a control that has answered: it
/// answers once.
#[test]
fn a_press_after_the_last_answers_nothing_more() {
    for part in ["button", "exit", "ask", "menu"] {
        let case = format!("{part}-press-after-last");
        let found = if part == "ask" { "0 1 2 3" } else { "0 1 2" };
        assert_eq!(unseen(&case), through(&case), "{case}");
        assert_eq!(seen(&case), found, "{case}");
    }
}

/// A finger lifted off a control between its taps has not left it: Qt
/// ends the hover a finger made as it lifts, which is no hand going away.
/// The count stands for the next tap, on every control.
#[test]
fn a_finger_lifted_between_taps_keeps_the_count() {
    for (case, found) in [
        ("button-touch-2-inside", "0 1"),
        ("exit-touch-2-inside", "0 1"),
        ("ask-touch-3-inside", "0 1 2"),
        ("menu-touch-2-inside", "0 1"),
    ] {
        assert_eq!(unseen(case), through(case), "{case}");
        assert_eq!(seen(case), found, "{case}");
    }
}

/// The focus leaving a keyboard count, or the pointer leaving the control
/// — between presses, or carried off held down, the mouse's or a finger
/// still down, and back on before it lets go —, calls the presses off
/// inside the reset: the next press is a first one. A press carried off
/// and back is one press, never two.
#[test]
fn the_focus_or_the_pointer_leaving_calls_the_presses_off() {
    for part in ["button", "exit", "ask", "menu"] {
        for how in [
            "focus-lost",
            "pointer-left",
            "pressed-off",
            "finger-left",
            "dragged-back",
            "system-dragged-back",
            "finger-dragged-back",
        ] {
            let case = format!("{part}-{how}");
            assert_eq!(unseen(&case), standing(1), "{case}");
            assert_eq!(seen(&case), "0 0", "{case}");
        }
    }
}

/// The hand pressing anything else between two presses starts the count
/// over, inside the reset: a finger's tap elsewhere is a finger leaving,
/// which no hover tells, and a click elsewhere gives up a count of the
/// keys, the focus left where it was.
#[test]
fn a_press_elsewhere_between_starts_the_count_over() {
    for part in ["button", "exit", "ask"] {
        for how in ["finger-elsewhere", "key-click-key"] {
            let case = format!("{part}-{how}");
            assert_eq!(unseen(&case), standing(1), "{case}");
            assert_eq!(seen(&case), "0 1", "{case}");
        }
    }
}

/// Through Qt Gui's road a second press quick after the first comes with
/// the double-click event Qt makes of the pair: each press counts once,
/// and the double-click event counts nothing.
#[test]
fn qt_guis_double_click_event_is_no_press() {
    for part in ["button", "exit", "ask", "menu"] {
        let quick = format!("{part}-system-3-quick");
        assert_eq!(unseen(&quick), standing(2), "{quick}");
        assert_eq!(seen(&quick), "0 1", "{quick}");
        let through = format!("{part}-system-3-through");
        assert_eq!(unseen(&through), self::through(&through), "{through}");
        assert_eq!(seen(&through), "0 1 2", "{through}");
    }
}

/// A finger carried off the control — and lifted there, or brought back
/// on and lifted there — has left it, its count given up, whether Qt Quick
/// dealt the move off alone at a frame or merged it with the lift; one
/// carried about inside the control has not. The count found right after
/// the move off tells the two deliveries apart, and nothing else differs.
#[test]
fn a_finger_carried_off_leaves_however_its_moves_are_dealt() {
    for part in ["button", "exit", "ask", "menu"] {
        for way in ["off", "off-back"] {
            let held = format!("{part}-finger-{way}-turn");
            let drawn = format!("{part}-finger-{way}-frame");
            assert_eq!(unseen(&held), standing(1), "{held}");
            assert_eq!(unseen(&drawn), standing(1), "{drawn}");
            // Held until the lift, the move off had not been dealt; dealt at the frame, it had left.
            assert_eq!(seen(&held), "0 1 0", "{held}");
            assert_eq!(seen(&drawn), "0 0 0", "{drawn}");
        }
        let all = if part == "ask" { "0 1 2" } else { "0 1" };
        for drawn in ["turn", "frame"] {
            let inside = format!("{part}-finger-inside-{drawn}");
            assert_eq!(unseen(&inside), through(&inside), "{inside}");
            assert_eq!(seen(&inside), all, "{inside}");
        }
    }
}

/// Each edge spot of the scene, and whether Qt Quick reads it on the
/// control (`QQuickItem::contains`: its left and top edges on it, its right
/// and bottom edges off it): at each edge the first whole pixel read on the
/// control or off it (`on`), the pixel inside it (`in`) and the pixel
/// outside it (`out`), and the corners.
const EDGES: [(&str, bool); 16] = [
    ("left-on", true),
    ("left-in", true),
    ("left-out", false),
    ("top-on", true),
    ("top-in", true),
    ("top-out", false),
    ("right-on", false),
    ("right-in", true),
    ("right-out", false),
    ("bottom-on", false),
    ("bottom-in", true),
    ("bottom-out", false),
    ("top-left", true),
    ("top-right", false),
    ("bottom-left", false),
    ("bottom-right", false),
];

/// A finger carried to a spot on an edge of the control, a pixel inside or
/// outside one, or a corner — and lifted there, or brought back where it
/// went down and lifted there — has left the control exactly where Qt
/// Quick reads the spot off it (which each case asks of the control), its
/// count given up; on it, the next tap counts on. Alike whether Qt Quick
/// dealt the move to the spot alone at a frame or merged it with the lift.
/// The hand presses whole pixels: the button stands on them wherever it is
/// laid out (the scene gives its place and size), so its spots are its
/// edges' own lines; a control laid out by its words may stand between
/// pixels (the question's pill on Linux), and its spots are the pixels
/// either side of each edge.
#[test]
fn a_finger_leaves_the_control_where_qt_quick_reads_it_off() {
    for part in ["button", "exit", "ask", "menu"] {
        for (spot, on) in EDGES {
            for path in ["stay", "back"] {
                for drawn in ["turn", "frame"] {
                    let case = format!("{part}-edge-{spot}-{path}-{drawn}");
                    let edge = trace(&format!("{case}/edge"));
                    assert!(
                        edge.starts_with(&format!("contains[{on}] whole[")),
                        "{case}: {edge}"
                    );
                    if part == "button" {
                        assert!(edge.ends_with("whole[true]"), "{case}: {edge}");
                    }
                    let (want, found) = match (on, part) {
                        (true, "ask") => (standing(2), "0 1"),
                        (true, _) => (through(&case), "0 1"),
                        (false, _) => (standing(1), "0 0"),
                    };
                    assert_eq!(unseen(&case), want, "{case}");
                    assert_eq!(seen(&case), found, "{case}");
                }
            }
        }
    }
}

/// A key pressed with a pointer still down on the control, the focus given
/// to the control before the case's first input and left there: a press
/// carried off the control — left there, or brought back on — has left it
/// before the key's press counts, which starts the count over, and the
/// pointer let go after it ends its own press only. Alike whether Qt Quick
/// dealt the finger's move off at a frame before the key or still held it
/// as the key went down — the count the key's press found tells the two
/// apart, nothing else does — and the mouse's, dealt as it moved. A pointer
/// kept on the control, a finger lifted before the key, and a key held down
/// as a pointer presses count on as two devices' presses do; a pointer let
/// go after the key completed a count answers nothing more, and one let go
/// with the key still down leaves the key's press down.
#[test]
fn a_key_pressed_with_a_pointer_down_counts_after_the_pointers_way() {
    for part in ["button", "exit", "ask", "menu"] {
        for name in ["still", "tapped", "mouse-still", "key-mouse", "key-finger"] {
            let case = format!("{part}-overlap-{name}");
            let want = if part == "ask" {
                standing(2)
            } else {
                through(&case)
            };
            assert_eq!(unseen(&case), want, "{case}");
            assert_eq!(seen(&case), "0 1", "{case}");
            assert_eq!(trace(&format!("{case}/focus")), "keys[true]", "{case}");
        }
        for name in ["off", "back", "lifted", "mouse-back"] {
            for drawn in ["turn", "frame"] {
                let case = format!("{part}-overlap-{name}-{drawn}");
                assert_eq!(unseen(&case), standing(1), "{case}");
                let held = drawn == "turn" && (name == "off" || name == "back");
                assert_eq!(seen(&case), if held { "0 1" } else { "0 0" }, "{case}");
                assert_eq!(trace(&format!("{case}/focus")), "keys[true]", "{case}");
            }
        }
    }
    let still = "button-3-overlap-still";
    assert_eq!(unseen(still), through(still));
    assert_eq!(seen(still), "0 1 2");
    for (drawn, found) in [("turn", "0 1 1"), ("frame", "0 0 1")] {
        let case = format!("button-3-overlap-back-{drawn}");
        assert_eq!(unseen(&case), standing(2), "{case}");
        assert_eq!(seen(&case), found, "{case}");
    }
    let old = "button-3-overlap-old-release";
    assert_eq!(unseen(old), standing(2));
    assert_eq!(trace(&format!("{old}/held")), "held[true false]");
}

/// The focus leaving with a key down on the control takes that key's press
/// along — its release goes where the focus went —, the pointer's count
/// beside it standing: nothing is left down once the pointer is up.
#[test]
fn a_key_down_as_the_focus_leaves_is_let_go_whoever_counts() {
    for part in ["button", "exit", "ask", "menu"] {
        let case = format!("{part}-overlap-mouse-key-blur");
        let want = if part == "ask" {
            standing(2)
        } else {
            through(&case)
        };
        assert_eq!(unseen(&case), want, "{case}");
        assert_eq!(trace(&format!("{case}/held")), "held[false]", "{case}");
    }
}

/// A key held down on a plain button or pill is let go at its own release,
/// or as the focus leaves, whatever else was pressed and let go meanwhile:
/// no press is left down, so the control counted after it counts its next
/// press rather than take it for a plain click.
#[test]
fn a_key_held_on_a_plain_control_leaves_no_press_down() {
    for (way, answers) in [
        ("button-plain-key-other", 1),
        ("button-plain-key-tab", 0),
        ("button-plain-key-mouse", 1),
        ("ask-plain-key-other", 1),
        ("ask-plain-key-tab", 0),
    ] {
        assert_eq!(trace(&format!("{way}/held")), "held[false]", "{way}");
        assert_eq!(unseen(way), answered_plain(way, answers, 1), "{way}");
    }
}

/// A key let go on a plain control that it went down before the focus came
/// to is no press of the control's: it answers the press of its own after
/// it, once.
#[test]
fn a_key_that_went_down_elsewhere_is_no_press_of_a_plain_control() {
    for part in ["button", "exit", "ask"] {
        let case = format!("{part}-stray-key");
        assert_eq!(trace(&format!("{case}/focus")), "keys[false true]");
        assert_eq!(trace(&format!("{case}/held")), "held[false]", "{case}");
        assert_eq!(unseen(&case), answered_plain(&case, 1, 0), "{case}");
    }
}

/// A finger nudged a pixel on the control and back, and one the control
/// was laid out anew under — a whole height further down, so the finger,
/// nudged and brought back where it went down, is off where the control
/// stands now —, never went off where the control stood as it pressed it:
/// the count goes on, whether each move was dealt alone at a frame or
/// merged with the lift.
#[test]
fn a_finger_the_control_moves_under_has_not_left_it() {
    for part in ["button", "exit", "ask", "menu"] {
        let found = if part == "ask" { "0 1 2" } else { "0 1" };
        for way in ["nudge", "relaid"] {
            for drawn in ["turn", "frame"] {
                let case = format!("{part}-finger-{way}-{drawn}");
                assert_eq!(unseen(&case), through(&case), "{case}");
                assert_eq!(seen(&case), found, "{case}");
            }
        }
    }
}

/// What a key between two presses did besides, as the scene saw it.
fn keys(case: &str) -> &'static str {
    trace(&format!("{case}/keys"))
}

/// A key pressed between two presses of a count presses nothing
/// elsewhere: a modifier alone, a key the control does not take, a
/// shortcut the window runs — the count stands, by the mouse, the keys or
/// a finger. A key that moves the focus gives a keyboard count up as the
/// focus leaves, and leaves a pointer's.
#[test]
fn a_key_between_presses_keeps_the_count_unless_it_moves_the_focus() {
    for between in ["shift", "control", "alt", "meta", "a", "shortcut", "tab"] {
        for by in ["mouse", "key", "touch"] {
            let case = format!("button-{by}-{between}-{by}");
            let ran = u32::from(between == "shortcut");
            let focus = if between == "tab" {
                "elsewhere"
            } else {
                "control"
            };
            assert_eq!(
                keys(&case),
                format!("shortcut[{ran}] focus[{focus}]"),
                "{case}"
            );
            if between == "tab" && by == "key" {
                assert_eq!(unseen(&case), standing(1), "{case}");
                assert_eq!(seen(&case), "0 1 0", "{case}");
            } else {
                assert_eq!(unseen(&case), through(&case), "{case}");
                assert_eq!(seen(&case), "0 1 1", "{case}");
            }
        }
    }
}
