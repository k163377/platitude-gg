//! Clicks on the app's own rows (`ReclickGesture` and the surfaces that
//! feed it) under real presses, on [`SCENE`]: the graph's rows and the lane
//! strip over them, HEAD's stand-in, the chip's card and the line under a
//! name in it, the left menu's rows and the lines an open one puts out, and
//! the window's watcher between them.
//! What a case says: how often the graph picked a row (`selected`), moved
//! (`switched`) or opened another worktree (`opened`), what the card did
//! (`picked` a row to go to, `chose` one to read, `followed` a line), how
//! often the stand-in was pressed, whether the graph's or the left menu's
//! gesture ended waiting to ask for a name (`graphArmed` / `navArmed`), how
//! often a wait ran out and asked for one (`renameAsked`), and how often a
//! left menu row clicked or went somewhere (`nav` / `navGone`);
//! and, apart, the double-click events Qt Gui sent the window (`qt`) and
//! those Qt Quick made of a finger's taps and sent a row (`tap`), which no
//! window is sent. Press by press, the earlier press the app's clock paired
//! each with and what each did (`presses`), and the double-click events Qt
//! sent with each (`qt_presses`) — Qt's own reading, which the answers do
//! not follow where it parts from the hand's.

use std::sync::OnceLock;

use super::child::{Said, run_scene, trace_in};

/// The scene the child runs, under `tests/presses`.
const SCENE: &str = "ReclickPresses.qml";

fn said() -> &'static Said {
    static SAID: OnceLock<Said> = OnceLock::new();
    SAID.get_or_init(|| run_scene(SCENE))
}

fn trace(case: &str) -> &'static str {
    trace_in(said(), case).unwrap_or_else(|why| panic!("{why}"))
}

/// What a case said, written as the counts it names, every other count 0.
fn answered(counts: &[(&str, u32)]) -> String {
    [
        "selected",
        "switched",
        "opened",
        "picked",
        "chose",
        "followed",
        "pin",
        "graphArmed",
        "nav",
        "navGone",
        "navArmed",
        "divider",
        "renameAsked",
    ]
    .iter()
    .map(|name| {
        let n = counts
            .iter()
            .find(|(k, _)| k == name)
            .map_or(0, |(_, n)| *n);
        format!("{name}[{n}]")
    })
    .collect::<Vec<_>>()
    .join(" ")
}

fn assert_cases(cases: &[&str], want: &str) {
    for case in cases {
        assert_eq!(trace(case), want, "{case}");
    }
}

/// Two clicks on a graph row made the platform's interval or more apart are
/// two clicks, the second arming the name box, however close together a
/// frozen window deals them — at the interval itself Qt Gui makes no double
/// either (strictly less). Through the lane strip, and stamped as the app
/// reads them, alike.
#[test]
fn clicks_made_apart_on_a_graph_row_are_two_however_they_are_dealt() {
    let two = answered(&[("selected", 2), ("graphArmed", 1)]);
    assert_cases(
        &[
            "row-apart",
            "row-edge",
            "row-apart-stamped",
            "lane-apart",
            "row-alone",
        ],
        &two,
    );
}

/// A double-click picks the row once and moves, its second press dealt in
/// time or late; a press held long before the second is still a double.
#[test]
fn a_double_click_on_a_graph_row_picks_once_however_late_its_second_press_is_dealt() {
    let double = answered(&[("selected", 1), ("switched", 1)]);
    assert_cases(
        &[
            "row-double",
            "row-double-late",
            "row-held-long",
            "lane-double",
            "lane-double-late",
        ],
        &double,
    );
}

/// A held double-click is two selection presses, never a move; a quick
/// click on another row is a click of its own.
#[test]
fn held_double_clicks_and_quick_clicks_elsewhere_pick_each_press() {
    let two = answered(&[("selected", 2)]);
    assert_cases(
        &["row-ctrl-double", "row-shift-double", "row-then-other"],
        &two,
    );
}

/// The card's rows are the graph row's target, and its double-tap is
/// counted release to release: a quick pair goes where the row leads, a pair
/// at or past the interval is two clicks. Where the hand held one press
/// longer than the other the two counts part, and the second press dropped
/// as a double's half meets no double-tap (`ReclickGesture`'s header).
#[test]
fn a_card_rows_pair_is_a_double_tap_or_two_clicks() {
    assert_eq!(
        trace("card-double"),
        answered(&[("picked", 1), ("chose", 1)])
    );
    let two = answered(&[("chose", 2), ("graphArmed", 1)]);
    assert_cases(&["card-edge", "card-apart", "card-alone"], &two);
    assert_eq!(
        trace("card-first-held"),
        answered(&[("picked", 1), ("chose", 1)])
    );
    assert_eq!(trace("card-second-held"), answered(&[("chose", 1)]));
}

/// The second press of a double-click begun on HEAD's stand-in, on its
/// card or on the line under a name in a card lands on the row the
/// stand-in or the card no longer covers, and picks, moves and opens
/// nothing there — dealt in time, or after the hush's own timer ran out.
#[test]
fn the_rest_of_a_double_click_begun_over_the_rows_moves_nothing_under_them() {
    let pin = answered(&[("pin", 1)]);
    assert_cases(
        &[
            "pin-double",
            "pin-double-late",
            "pin-double-ctrl",
            "pin-over-carried",
            "pin-over-carried-late",
            "pin-card-double",
            "pin-card-double-late",
        ],
        &pin,
    );
    let followed = answered(&[("followed", 1)]);
    assert_cases(&["mate-double", "mate-double-late"], &followed);
}

/// A press made past the double-click window, or the press after the
/// double's second, is a gesture of its own: the hush is over.
#[test]
fn a_press_that_is_no_rest_of_that_double_click_is_answered() {
    assert_cases(
        &["pin-apart", "pin-third", "pin-card-apart"],
        &answered(&[("selected", 1), ("pin", 1)]),
    );
    assert_eq!(
        trace("mate-apart"),
        answered(&[("selected", 1), ("followed", 1)])
    );
}

/// The left menu's rows answer at the release, timed by their presses: two
/// clicks made apart arm the name box whatever the window deals together,
/// a press held past the interval before the next included; a double-click
/// goes there, its second press dealt late or not.
#[test]
fn a_left_menu_row_times_its_clicks_by_their_presses() {
    let two = answered(&[("nav", 2), ("navArmed", 1)]);
    assert_cases(
        &["nav-apart", "nav-edge", "nav-held-long", "nav-alone"],
        &two,
    );
    let double = answered(&[("nav", 1), ("navGone", 1)]);
    assert_cases(&["nav-double", "nav-double-late"], &double);
}

/// Anything between two clicks on one target makes the second a first one,
/// though all of it is dealt in one turn: another pane, a card, a right
/// press, a press dragged off, an arrow taking the history elsewhere, the
/// history moving with no press, another row.
#[test]
fn something_between_two_clicks_dealt_in_one_turn_makes_the_second_a_first() {
    assert_cases(
        &[
            "nav-pane-nav",
            "nav-right-nav",
            "nav-drag-nav",
            "nav-key-nav",
            "nav-acted-nav",
            "nav-other-nav",
        ],
        &answered(&[("nav", 2)]),
    );
    // The press on the card's row closes the card and lands on the graph.
    assert_eq!(
        trace("nav-card-nav"),
        answered(&[("selected", 1), ("nav", 2)])
    );
    assert_cases(
        &["row-pane-row", "row-key-row"],
        &answered(&[("selected", 2)]),
    );
    // A press on another row (the card's, which the first press closed), a
    // right press and a held click each pick a row too, as a press there does.
    assert_cases(
        &["row-card-row", "row-right-row", "row-ctrl-row"],
        &answered(&[("selected", 3)]),
    );
    assert_eq!(
        trace("card-pane-card"),
        answered(&[("selected", 1), ("chose", 1)])
    );
}

/// A target's second click, then a press elsewhere, then a click on it again,
/// all dealt in one turn: the last is a first click, and the wait the second
/// armed goes with it.
#[test]
fn a_press_elsewhere_after_a_second_click_in_the_same_turn_ends_its_wait() {
    assert_eq!(trace("nav-second-pane-nav"), answered(&[("nav", 3)]));
    assert_eq!(trace("row-second-pane-row"), answered(&[("selected", 3)]));
}

/// On the left menu a held click is a click like any other — nothing there
/// builds a choice — so the click after it is the second on that row.
#[test]
fn a_held_click_on_a_left_menu_row_is_its_click() {
    assert_eq!(
        trace("nav-ctrl-nav"),
        answered(&[("nav", 3), ("navArmed", 1)])
    );
}

/// What Qt Gui and the graph ended on in a case: how many double-click
/// events Qt sent, the graph's current row and the commit it last picked
/// (the first two characters of its id; none where it picked none).
fn qt(case: &str) -> &'static str {
    trace(&format!("{case}/qt"))
}

fn qt_said(doubles: u32, row: i32, oid: &str) -> String {
    format!("double[{doubles}] row[{row}] oid[{oid}]")
}

/// A finger's press elsewhere between the two presses of a double-click
/// begun on HEAD's stand-in, on its card or on the line under a name: Qt
/// Gui still sends the mouse's double-click, and the row the stand-in or
/// the card no longer covers picks, moves and opens nothing — a commit's
/// row or another worktree's, before or after the hush's own timer, the
/// hand carried back to where it was or not.
#[test]
fn a_finger_between_the_presses_of_a_double_click_lets_nothing_through() {
    for case in [
        "touch-pin",
        "touch-pin-late",
        "touch-pin-back",
        "touch-carried",
        "touch-carried-late",
        "touch-pin-card",
        "touch-pin-card-late",
    ] {
        assert_eq!(trace(case), answered(&[("pin", 1)]), "{case}");
        assert_eq!(qt(case), qt_said(1, -1, ""), "{case}");
    }
    for case in ["touch-mate", "touch-mate-late"] {
        assert_eq!(trace(case), answered(&[("followed", 1)]), "{case}");
        assert_eq!(qt(case), qt_said(1, -1, ""), "{case}");
    }
}

/// The finger's press breaks a row's two clicks — no name box — and the
/// double-click Qt Gui reads across it is still the row's double-click.
#[test]
fn a_finger_between_a_rows_clicks_breaks_the_name_not_the_double_click() {
    assert_eq!(
        trace("touch-row"),
        answered(&[("selected", 2), ("switched", 1)])
    );
    assert_eq!(qt("touch-row"), qt_said(1, 0, "c0"));
}

/// A finger's double-tap on HEAD's stand-in: its second tap, inside the
/// interval and the tap distance of the first, is the rest of it — the row
/// the stand-in no longer covers picks and moves nothing. Past the distance
/// or the interval, or after the first tap was carried past the distance,
/// the second tap is one of its own, and picks the row.
#[test]
fn a_fingers_double_tap_is_paired_as_qt_quick_measures_one() {
    assert_eq!(trace("pin-finger-double"), answered(&[("pin", 1)]));
    assert_eq!(qt("pin-finger-double"), qt_said(0, -1, ""));
    for case in ["pin-finger-far", "pin-finger-late", "pin-finger-carried"] {
        assert_eq!(
            trace(case),
            answered(&[("pin", 1), ("selected", 1)]),
            "{case}"
        );
        assert_eq!(qt(case), qt_said(0, 0, "c0"), "{case}");
    }
}

/// A mouse press elsewhere between the stand-in's press and the next pairs
/// with neither: Qt Gui reads no double, and the next press is a click.
#[test]
fn a_mouse_press_elsewhere_after_the_stand_in_makes_the_next_a_click() {
    assert_eq!(
        trace("pin-pane-pin"),
        answered(&[("selected", 1), ("pin", 1)])
    );
    assert_eq!(qt("pin-pane-pin"), qt_said(0, 0, "c0"));
}

/// The hand carried past Qt's distance between the stand-in's press and the
/// next, or there and back: Qt Gui reads no double-click, and the next
/// press is a click on the row it lands on — plain or held, dealt in time
/// or late, a commit's row, another worktree's, the lane strip's. Inside the
/// distance it is still the rest of the double-click, whatever is held.
#[test]
fn a_press_the_hand_moved_away_for_is_a_click_of_its_own() {
    let one = answered(&[("selected", 1), ("pin", 1)]);
    for (case, row, oid) in [
        ("pin-moved-row", 1, "c1"),
        ("pin-moved-row-ctrl", 1, "c1"),
        ("pin-moved-row-shift", 1, "c1"),
        ("pin-moved-row-late", 1, "c1"),
        ("pin-moved-row-held", 1, "c1"),
        ("pin-moved-carried", 2, ""),
        ("pin-moved-lane", 0, "c0"),
        ("pin-beyond", 0, "c0"),
        ("pin-away-back", 0, "c0"),
    ] {
        assert_eq!(trace(case), one, "{case}");
        assert_eq!(qt(case), qt_said(0, row, oid), "{case}");
    }
    for case in ["pin-within", "pin-still-shift"] {
        assert_eq!(trace(case), answered(&[("pin", 1)]), "{case}");
        assert_eq!(qt(case), qt_said(1, -1, ""), "{case}");
    }
}

/// Rows with no name are targets of their own: a quick click on another
/// one is its click — by a hand, after the double-click window's guard,
/// held, by a run, or across the edge the two share, where Qt Gui reads a
/// double-click and the row it lands on goes with it; a finger's taps there
/// alike, both rows' taps, which Qt Quick pairs as it deals them as a
/// mouse, however they are dealt. Two on the same one are a double-click,
/// or two clicks with no name box.
#[test]
fn a_quick_click_on_another_row_with_no_name_is_its_click() {
    let two = answered(&[("selected", 2)]);
    for case in [
        "unlabeled-other",
        "unlabeled-other-held",
        "unlabeled-other-guard",
        "unlabeled-other-apart",
        "unlabeled-other-ctrl",
        "unlabeled-run",
    ] {
        assert_eq!(trace(case), two, "{case}");
        assert_eq!(qt(case), qt_said(0, 4, "c4"), "{case}");
    }
    for case in ["unlabeled-edge", "unlabeled-edge-held"] {
        assert_eq!(
            trace(case),
            answered(&[("selected", 2), ("switched", 1)]),
            "{case}"
        );
        assert_eq!(qt(case), qt_said(1, 4, "c4"), "{case}");
    }
    for case in [
        "unlabeled-edge-taps",
        "unlabeled-edge-taps-frame",
        "unlabeled-edge-taps-held",
    ] {
        assert_eq!(
            trace(case),
            answered(&[("selected", 2), ("switched", 1)]),
            "{case}"
        );
        assert_eq!(
            presses(case),
            "1[- selected] 2[1 selected switched]",
            "{case}"
        );
        assert_eq!(qt_presses(case), "1[0] 2[1]", "{case}");
    }
    assert_eq!(
        trace("unlabeled-same"),
        answered(&[("selected", 1), ("switched", 1)])
    );
    assert_eq!(qt("unlabeled-same"), qt_said(1, 3, "c3"));
    assert_eq!(trace("unlabeled-same-run"), answered(&[("selected", 1)]));
    assert_eq!(qt("unlabeled-same-run"), qt_said(0, 3, "c3"));
    assert_eq!(trace("unlabeled-same-apart"), two);
    assert_eq!(qt("unlabeled-same-apart"), qt_said(0, 3, "c3"));
    for case in ["labeled-unlabeled", "labeled-unlabeled-run"] {
        assert_eq!(trace(case), two, "{case}");
        assert_eq!(qt(case), qt_said(0, 3, "c3"), "{case}");
    }
    assert_eq!(trace("unlabeled-labeled"), two);
    assert_eq!(qt("unlabeled-labeled"), qt_said(0, 0, "c0"));
    assert_eq!(
        trace("unlabeled-labeled-run"),
        answered(&[("selected", 3), ("graphArmed", 1)])
    );
    assert_eq!(qt("unlabeled-labeled-run"), qt_said(0, 0, "c0"));
}

/// How many double-clicks Qt Quick made of a finger's taps in the case —
/// sent to an item, never the window, so a case's `qt` line never counts
/// them.
fn taps(case: &str) -> &'static str {
    trace(&format!("{case}/tap"))
}

/// Press by press, the press of the case each was paired with (`-` for
/// none) — and after a `/` the one it closes a double-click with on the
/// parts that answer one, where that is another: a finger's tap no such
/// part took (the bare ground, a card's row) closes none and opens none —
/// and what it did until the next, the rename waits standing after it.
fn presses(case: &str) -> &'static str {
    trace(&format!("{case}/presses"))
}

/// Press by press, the double-click events Qt sent with it.
fn qt_presses(case: &str) -> &'static str {
    trace(&format!("{case}/qtpresses"))
}

/// The times the window's own Escape shortcut ran in `case`.
fn shortcuts(case: &str) -> &'static str {
    trace(&format!("{case}/shortcuts"))
}

/// What a target over the rows answers its first tap with.
const OVER: [(&str, (&str, u32)); 4] = [
    ("pin", ("pin", 1)),
    ("carried", ("pin", 1)),
    ("card", ("pin", 1)),
    ("mate", ("followed", 1)),
];

/// Where a finger went before its next tap decides that tap the same
/// whether Qt Quick dealt the move away alone at a frame or merged it with
/// the lift: inside the tap distance it is the rest of a double-tap; past
/// it, lifted there or brought back, a tap of its own. Over the rows — the
/// stand-in over a commit's row or another worktree's, its card, the line
/// under a name — the rest is the hushed gesture's and picks nothing, and
/// a tap of its own picks its row; nothing moves, Qt Quick's double-click
/// of a finger carried past and back inside one frame included, before or
/// after the hush's own timer. On the rows, the lane strip and the left
/// menu a double-tap goes where it leads, and a tap of its own after one
/// on the same row is a click of its own, which picks the row again and,
/// made inside the interval of the first's press, asks for no name.
#[test]
fn a_fingers_way_decides_its_next_tap_however_its_moves_are_dealt() {
    for (target, first) in OVER {
        let own = answered(&[first, ("selected", 1)]);
        for drawn in ["turn", "frame"] {
            let near = format!("{target}-finger-near-{drawn}");
            assert_eq!(trace(&near), answered(&[first]), "{near}");
            for way in ["far", "back"] {
                let case = format!("{target}-finger-{way}-{drawn}");
                assert_eq!(trace(&case), own, "{case}");
            }
        }
        let late = format!("{target}-finger-back-late");
        assert_eq!(trace(&late), own, "{late}");
    }
    for target in ["row", "lane"] {
        for drawn in ["turn", "frame"] {
            let near = format!("{target}-finger-near-{drawn}");
            assert_eq!(
                trace(&near),
                answered(&[("selected", 1), ("switched", 1)]),
                "{near}"
            );
            for way in ["far", "back"] {
                let case = format!("{target}-finger-{way}-{drawn}");
                assert_eq!(trace(&case), answered(&[("selected", 2)]), "{case}");
            }
        }
    }
    for target in ["nav", "facts"] {
        for drawn in ["turn", "frame"] {
            let near = format!("{target}-finger-near-{drawn}");
            assert_eq!(
                trace(&near),
                answered(&[("nav", 1), ("navGone", 1)]),
                "{near}"
            );
            for way in ["far", "back"] {
                let case = format!("{target}-finger-{way}-{drawn}");
                assert_eq!(trace(&case), answered(&[("nav", 2)]), "{case}");
            }
        }
    }
    // Both deliveries were taken: Qt Quick made a double-click of the finger carried past and back only where it was
    // dealt the moves merged. The card's first tap, which the card's own handler takes as a finger, it never pairs.
    for target in ["pin", "carried", "mate", "row", "lane", "nav", "facts"] {
        assert_eq!(
            taps(&format!("{target}-finger-back-turn")),
            "tap[1]",
            "{target}"
        );
        assert_eq!(
            taps(&format!("{target}-finger-back-frame")),
            "tap[0]",
            "{target}"
        );
    }
}

/// A row of the chip's own card counts a finger's taps as its handler
/// counts them — within the tap distance, release to release — on every
/// move the window was dealt: a tap carried past the handler's drag
/// threshold, lifted there or brought back, is no tap, however Qt Quick
/// dealt its moves (merged with the lift, or the move away alone at a
/// frame, which the handler then reads itself). The next tap is no double-
/// tap's second: it chooses the name again, a click of its own, which made
/// inside the interval of the first's press asks for no name. A tap carried
/// inside the distance and the next are a double-tap, which goes where the
/// row leads — the frame drawn however late: with the window held still
/// past the handler's long press before it, the finger down, the taps are a
/// double-tap all the same (the frame is drawn in the finger's turn, and the
/// long press is a wall-clock timer).
/// The card's row takes the finger itself: Qt Quick makes no double-click
/// of its taps.
#[test]
fn a_card_rows_taps_are_read_on_their_whole_way() {
    for drawn in ["turn", "frame", "frame-held"] {
        let near = format!("list-finger-near-{drawn}");
        assert_eq!(
            trace(&near),
            answered(&[("picked", 1), ("chose", 1)]),
            "{near}"
        );
        assert_eq!(presses(&near), "1[- chose] 2[1/- picked]", "{near}");
        if drawn == "frame-held" {
            continue;
        }
        for way in ["far", "back"] {
            let case = format!("list-finger-{way}-{drawn}");
            assert_eq!(trace(&case), answered(&[("chose", 2)]), "{case}");
            assert_eq!(presses(&case), "1[- chose] 2[- chose]", "{case}");
            assert_eq!(taps(&case), "tap[0]", "{case}");
        }
    }
}

/// The card's double-tap is timed release to release, as its handler times
/// one, whatever the presses' own times say: a first tap held long and a
/// quick second are one; so are a long first and a second pressed past the
/// interval of the first's press, which chooses the name on its own as the
/// graph reads it, and whose double-tap takes the wait it armed off again.
/// A second held long pairs with none — the press the graph read as a
/// double's second chooses nothing (the safe side, `ReclickGesture`). Alike
/// dealt in one turn or with a frame drawn between. A mouse's double-click
/// held with Ctrl or Shift is two selection presses, and no move.
#[test]
fn a_card_rows_double_tap_is_timed_release_to_release() {
    for drawn in ["turn", "frame"] {
        let first = format!("list-tap-first-held-{drawn}");
        assert_eq!(
            trace(&first),
            answered(&[("picked", 1), ("chose", 1)]),
            "{first}"
        );
        assert_eq!(presses(&first), "1[- chose] 2[1/- picked]", "{first}");
        let second = format!("list-tap-second-held-{drawn}");
        assert_eq!(trace(&second), answered(&[("chose", 1)]), "{second}");
        assert_eq!(presses(&second), "1[- chose] 2[1/-]", "{second}");
        let late = format!("list-tap-first-held-late-{drawn}");
        assert_eq!(
            trace(&late),
            answered(&[("picked", 1), ("chose", 2)]),
            "{late}"
        );
        assert_eq!(presses(&late), "1[- chose] 2[- picked chose]", "{late}");
    }
    for case in ["list-ctrl-double", "list-shift-double"] {
        assert_eq!(trace(case), answered(&[("selected", 2)]), "{case}");
        assert_eq!(presses(case), "1[- selected] 2[1 selected]", "{case}");
    }
}

/// A double-tap of the hand's after a tap carried past the tap distance and
/// back — the carried tap pairs with none, the next two are the double-tap
/// —, on every surface: answered once, at the second's press, where its
/// press lands — the row it moves to, the worktree it opens, the left menu's
/// row it goes to; the card's row at the release, as its double-tap comes.
/// The tap before it is a tap of its own, choosing or picking its row; on
/// the row the carried tap was its first click, a second click made inside
/// the interval of the carried tap's press, which asks for no name. The
/// same however the moves were dealt, press by press.
#[test]
fn a_double_tap_after_a_carried_tap_is_answered_once_on_its_own_pair() {
    let rows = "1[- selected] 2[- selected] 3[2 switched]";
    let row = answered(&[("selected", 2), ("switched", 1)]);
    let behind = "1[- pin] 2[- selected] 3[2 switched]";
    let over = answered(&[("pin", 1), ("selected", 1), ("switched", 1)]);
    let cases = [
        ("row", rows, row.clone()),
        ("lane", rows, row),
        (
            "nav",
            "1[- nav] 2[- nav] 3[2 navGone]",
            answered(&[("nav", 2), ("navGone", 1)]),
        ),
        (
            "facts",
            "1[- nav] 2[- nav] 3[2 navGone]",
            answered(&[("nav", 2), ("navGone", 1)]),
        ),
        ("pin", behind, over.clone()),
        ("card", behind, over),
        (
            "carried",
            "1[- pin] 2[- selected] 3[2 selected opened]",
            answered(&[("pin", 1), ("selected", 2), ("opened", 1)]),
        ),
        (
            "mate",
            "1[- followed] 2[- selected] 3[2 switched]",
            answered(&[("followed", 1), ("selected", 1), ("switched", 1)]),
        ),
        (
            "list",
            "1[- chose] 2[- chose] 3[2/- picked]",
            answered(&[("picked", 1), ("chose", 2)]),
        ),
    ];
    for (target, each, all) in cases {
        for drawn in ["turn", "frame"] {
            let case = format!("{target}-finger-back-{drawn}-double");
            assert_eq!(trace(&case), all, "{case}");
            assert_eq!(presses(&case), each, "{case}");
        }
    }
}

/// What Qt sent with each press of those double-taps: its own reading,
/// which the answers above do not follow. Dealt the carried tap as a mouse
/// with its moves merged into the lift (`turn`), Qt Quick saw no carry: it
/// paired that tap with the next and sent its double-click with the second
/// press — Qt's alone — and, that pair spent, none with the third — the
/// hand's alone. Dealt the move away at a frame (`frame`), it paired neither
/// with the carried tap, and the second and the third — both. A tap a part
/// takes as a finger (a card's row) is none of Qt Quick's mouse taps.
#[test]
fn qt_quick_pairs_those_taps_as_its_frames_fell() {
    for target in ["row", "lane", "nav", "facts", "pin", "carried", "mate"] {
        let turn = format!("{target}-finger-back-turn-double");
        assert_eq!(qt_presses(&turn), "1[0] 2[1] 3[0]", "{turn}");
        let frame = format!("{target}-finger-back-frame-double");
        assert_eq!(qt_presses(&frame), "1[0] 2[0] 3[1]", "{frame}");
    }
    for drawn in ["turn", "frame"] {
        let card = format!("card-finger-back-{drawn}-double");
        assert_eq!(qt_presses(&card), "1[0] 2[0] 3[1]", "{card}");
        let list = format!("list-finger-back-{drawn}-double");
        assert_eq!(qt_presses(&list), "1[0] 2[0] 3[0]", "{list}");
    }
}

/// Whether a case's spots on the open row's lines lie on the lines named:
/// one going somewhere of its own (`goes`), one going nowhere.
fn facts_spots(case: &str) -> &'static str {
    trace(&format!("{case}/facts"))
}

/// The lines an open row of the left menu puts out: a double-click on one
/// going somewhere of its own is two presses of it — the graph follows the
/// line at the first, the second follows nothing, and the row leads
/// nowhere, though both presses are the hand's double-click —; two clicks
/// made apart follow it twice. On a line going nowhere the clicks and the
/// double-click are the row's, as on its own line. A finger's taps alike.
#[test]
fn a_double_click_on_a_line_going_somewhere_is_two_presses_of_it() {
    let cases = [
        "facts-goes-double",
        "facts-goes-apart",
        "facts-goes-taps",
        "facts-nowhere-double",
        "facts-nowhere-apart",
        "facts-nowhere-taps",
    ];
    for case in cases {
        assert_eq!(facts_spots(case), "goes[true] nowhere[false]", "{case}");
    }
    assert_cases(
        &["facts-goes-double", "facts-goes-taps"],
        &answered(&[("followed", 1)]),
    );
    for case in ["facts-goes-double", "facts-goes-taps"] {
        assert_eq!(presses(case), "1[- followed] 2[1]", "{case}");
    }
    assert_eq!(trace("facts-goes-apart"), answered(&[("followed", 2)]));
    assert_cases(
        &["facts-nowhere-double", "facts-nowhere-taps"],
        &answered(&[("nav", 1), ("navGone", 1)]),
    );
    assert_eq!(
        trace("facts-nowhere-apart"),
        answered(&[("nav", 2), ("navArmed", 1)])
    );
}

/// Three taps where something over the rows went with the first, each held
/// a while: the second is the rest of that double-tap, the third a tap of
/// its own — it picks its row and moves nothing, though Qt Quick pairs it
/// with the second (and sends the row its double-click) where the first
/// went to the card's row, which takes a finger itself; dealt once the
/// hush's own timer has run out alike. A double-tap made a while after them
/// goes where it leads: nothing of theirs is held against it. The mouse's
/// three clicks alike. Another worktree's row picks with every press of
/// its own, a double-click's second included.
#[test]
fn a_third_tap_after_a_hushed_double_tap_picks_and_moves_nothing() {
    for (target, first) in OVER {
        let third = answered(&[first, ("selected", 1)]);
        for case in [
            format!("{target}-tap-third"),
            format!("{target}-click-third"),
        ] {
            assert_eq!(trace(&case), third, "{case}");
        }
        assert_eq!(taps(&format!("{target}-tap-third")), "tap[1]", "{target}");
        let then = format!("{target}-tap-third-then");
        let (picks, leads) = if target == "carried" {
            (3, "opened")
        } else {
            (2, "switched")
        };
        assert_eq!(
            trace(&then),
            answered(&[first, ("selected", picks), (leads, 1)]),
            "{then}"
        );
        assert_eq!(taps(&then), "tap[2]", "{then}");
    }
    assert_eq!(
        trace("card-tap-third-hush"),
        answered(&[("pin", 1), ("selected", 1)])
    );
    assert_eq!(taps("card-tap-third-hush"), "tap[1]");
}

/// A finger's tap no part answering double-clicks took — the bare ground
/// two pixels under the graph's last row or the left menu's, or a row of a
/// chip's card two pixels inside its edge, which takes the finger itself —
/// opens no double-tap and closes none: the tap on the row after it, inside
/// the interval and the tap distance, is a first one, and only the next tap
/// on the row is a double-tap's second, which goes where the row leads,
/// once. The first tap on the row picks it — the left menu's at its
/// release —; after the card's row, the graph's row beside it is the row
/// the card's tap clicked, and the hand's two presses there are one
/// double-click on it, whose second picks nothing more. Dealt in one turn,
/// with a frame drawn between, or with the window held still past the
/// interval between them, the taps' own times kept, alike; Qt Quick pairs
/// the same taps.
#[test]
fn a_tap_no_part_took_opens_no_double_tap_on_the_rows() {
    let paths = [
        (
            "graph",
            "1[-] 2[1/- selected]",
            "3[-/2 switched]",
            ("selected", 1),
            ("switched", 1),
        ),
        (
            "nav",
            "1[-] 2[1/- nav]",
            "3[-/2 navGone]",
            ("nav", 1),
            ("navGone", 1),
        ),
        (
            "card",
            "1[- chose] 2[1/-]",
            "3[-/2 switched]",
            ("chose", 1),
            ("switched", 1),
        ),
    ];
    for (path, once, third, first, moved) in paths {
        for drawn in ["turn", "frame", "held"] {
            let case = format!("{path}-miss-{drawn}");
            assert_eq!(trace(&case), answered(&[first]), "{case}");
            assert_eq!(presses(&case), once, "{case}");
            assert_eq!(qt_presses(&case), "1[0] 2[0]", "{case}");
            let again = format!("{path}-miss-again-{drawn}");
            assert_eq!(trace(&again), answered(&[first, moved]), "{again}");
            assert_eq!(presses(&again), format!("{once} {third}"), "{again}");
            assert_eq!(qt_presses(&again), "1[0] 2[0] 3[1]", "{again}");
        }
    }
}

/// A finger's tap over HEAD's stand-in after a tap no row takes — on the
/// boundary between the graph column and the message column, or on the
/// bare ground under the last row — is the hand's second after that tap,
/// and the first of a double-tap on the parts all the same: the tap after
/// it, on the row the stand-in left, is the rest of the gesture the
/// stand-in hushed, read on either pair — it picks, moves and opens
/// nothing, and is the first of no double-tap: the tap after it picks its
/// row and moves nothing. Dealt in one turn, with a frame between, with the
/// window held past the interval, or once the hush's own timer has run
/// out, alike. Made the interval after the stand-in's, the tap is one of
/// its own and picks its row.
#[test]
fn the_rest_of_a_stand_in_tap_after_a_tap_no_row_takes_moves_nothing() {
    for (path, qt_quick) in [
        ("pin-after-divider", "1[0] 2[1] 3[0]"),
        ("pin-after-ground", "1[0] 2[0] 3[1]"),
    ] {
        for drawn in ["turn", "frame", "held", "late"] {
            let case = format!("{path}-{drawn}");
            assert_eq!(trace(&case), answered(&[("pin", 1)]), "{case}");
            assert_eq!(presses(&case), "1[-] 2[1/- pin] 3[-/2]", "{case}");
            assert_eq!(qt_presses(&case), qt_quick, "{case}");
        }
    }
    for drawn in ["turn", "frame"] {
        let then = format!("pin-after-divider-{drawn}-then");
        assert_eq!(
            trace(&then),
            answered(&[("pin", 1), ("selected", 1)]),
            "{then}"
        );
        assert_eq!(
            presses(&then),
            "1[-] 2[1/- pin] 3[-/2] 4[3/- selected]",
            "{then}"
        );
    }
    assert_eq!(
        trace("pin-after-divider-apart"),
        answered(&[("pin", 1), ("selected", 1)])
    );
    assert_eq!(
        presses("pin-after-divider-apart"),
        "1[-] 2[1/- pin] 3[- selected]"
    );
}

/// A finger's tap on the boundary between the graph column and the message
/// column pairs with a row's tap before it, as Qt Quick pairs them and
/// sends the boundary its double-click, which spends the row's tap: the
/// boundary answers it with nothing, the first tap not its own, and the
/// next tap on the row is a first one — it picks the row and moves nothing
/// — and the tap after it is the double-tap's second, which goes where the
/// row leads. Dealt in one turn, with a frame between, with the window held
/// past the interval, or the taps after the boundary's once the graph's
/// double-click window has run out, alike. Two taps on the boundary itself
/// are its double-tap.
#[test]
fn a_tap_on_the_column_boundary_spends_the_rows_tap_it_pairs_with() {
    for drawn in ["turn", "frame", "held", "late"] {
        let case = format!("divider-between-{drawn}");
        assert_eq!(trace(&case), answered(&[("selected", 2)]), "{case}");
        assert_eq!(presses(&case), "1[- selected] 2[1] 3[- selected]", "{case}");
        assert_eq!(qt_presses(&case), "1[0] 2[1] 3[0]", "{case}");
        let then = format!("{case}-then");
        assert_eq!(
            trace(&then),
            answered(&[("selected", 2), ("switched", 1)]),
            "{then}"
        );
        assert_eq!(
            presses(&then),
            "1[- selected] 2[1] 3[- selected] 4[3 switched]",
            "{then}"
        );
        assert_eq!(qt_presses(&then), "1[0] 2[1] 3[0] 4[1]", "{then}");
    }
    assert_eq!(trace("divider-taps"), answered(&[("divider", 1)]));
    assert_eq!(presses("divider-taps"), "1[-] 2[1/- divider]");
    assert_eq!(qt_presses("divider-taps"), "1[0] 2[1]");
}

/// A mouse's double-click begun on the boundary between the graph column and
/// the message column, its second press carried off the boundary onto the
/// row beside it — the message's side or the lanes' — inside the
/// double-click distance: Qt Gui pairs the two and sends its double-click
/// event, but the double-click is the boundary's, which the second press
/// never reached; on the row it is a click of its own, which picks the row
/// and moves nothing. Dealt in one turn or with the window held past the
/// interval before the second press, alike. A double-click of the row's own
/// after it moves the worktree: its first press, a second click on the row
/// past the interval, waits for a name, which the second press drops.
#[test]
fn a_double_click_begun_on_the_column_boundary_is_no_rows() {
    for side in ["right", "left"] {
        for drawn in ["turn", "held"] {
            let case = format!("divider-drift-{side}-{drawn}");
            assert_eq!(trace(&case), answered(&[("selected", 1)]), "{case}");
            assert_eq!(presses(&case), "1[-] 2[1/- selected]", "{case}");
            assert_eq!(qt_presses(&case), "1[0] 2[1]", "{case}");
            let then = format!("{case}-then");
            assert_eq!(
                trace(&then),
                answered(&[("selected", 2), ("switched", 1)]),
                "{then}"
            );
            assert_eq!(
                presses(&then),
                "1[-] 2[1/- selected] 3[- selected graphArmed] 4[3 switched]",
                "{then}"
            );
            assert_eq!(qt_presses(&then), "1[0] 2[1] 3[0] 4[1]", "{then}");
        }
    }
}

/// Two clicks on one target with the hand carried past the double-click
/// distance between them are no double-click: each picks the target. The
/// second asks for the name only made the platform's interval or more after
/// the first, press to press — at the interval itself, as Qt Gui makes no
/// double there either — and inside it asks for none: a graph row, a left
/// menu row, which answers at the release, and a row of the chip's card
/// alike, the two dealt in one turn or with the window held still between
/// them. So does an open row's own line after a click on its line going
/// somewhere, which made the row the one last clicked: spaced from that
/// click's press.
#[test]
fn a_second_click_off_the_first_asks_for_the_name_only_past_the_interval() {
    for (target, first, click) in [
        ("row", "selected", "selected"),
        ("nav", "nav", "nav"),
        ("card", "chose", "chose"),
        ("line", "followed", "nav"),
    ] {
        let both = if first == click {
            vec![(click, 2)]
        } else {
            vec![(first, 1), (click, 1)]
        };
        for drawn in ["turn", "held"] {
            let short = format!("{target}-far-short-{drawn}");
            assert_eq!(trace(&short), answered(&both), "{short}");
            assert_eq!(
                presses(&short),
                format!("1[- {first}] 2[- {click}]"),
                "{short}"
            );
            for gap in ["edge", "long"] {
                let case = format!("{target}-far-{gap}-{drawn}");
                let asked = [both.as_slice(), &[("renameAsked", 1)]].concat();
                assert_eq!(trace(&case), answered(&asked), "{case}");
                assert_eq!(
                    presses(&case),
                    format!("1[- {first}] 2[- {click} renameAsked]"),
                    "{case}"
                );
            }
        }
    }
}

/// A double-click and a double-tap on a part that goes as it leads — a
/// left menu row whose tab is brought to the front, an open row's line
/// going nowhere whose lines go as a box comes up on the row, another
/// worktree's row of a graph whose tab is brought to the front — lead once,
/// and the press that leads does all else it does first: nothing of the
/// part runs on after it is gone (the child says no script error, which
/// fails every case).
#[test]
fn a_double_click_on_a_part_that_goes_as_it_leads_leads_last() {
    for how in ["double", "tap"] {
        for target in ["torn-row", "torn-line"] {
            let case = format!("{target}-{how}");
            assert_eq!(
                trace(&case),
                answered(&[("nav", 1), ("navGone", 1)]),
                "{case}"
            );
        }
        let carried = format!("torn-carried-{how}");
        assert_eq!(
            trace(&carried),
            answered(&[("selected", 2), ("opened", 1)]),
            "{carried}"
        );
    }
}

/// A click on a card's row carried along before it lets go is a tap while
/// its handler reads it as one — each axis's distance rounded to a whole
/// pixel, then strictly past the drag threshold
/// (`QQuickPointerHandlerPrivate::dragOverThreshold`): carried the threshold
/// and 0.4 pixels more it is a tap, and the click after it where it let go
/// makes a double-tap, which goes where the row leads; carried 0.5 more it
/// is none, and the click after it is a click of its own.
#[test]
fn a_card_rows_tap_is_carried_past_its_threshold_as_qt_quick_rounds_it() {
    assert_eq!(
        trace("card-carried-under"),
        answered(&[("chose", 2), ("picked", 1)])
    );
    assert_eq!(trace("card-carried-over"), answered(&[("chose", 2)]));
}

/// A row clicked again past the interval waits for a name; a press
/// elsewhere, an arrow taking the history elsewhere or the history moving
/// before the wait runs out ends it, and a key pressed in it — a letter, or
/// Escape a shortcut of the window's takes — has it run out with no name
/// asked for: the box would come up under the hand gone elsewhere and take
/// the keyboard from there. Dealt in the turn of the second click or with the
/// window held past the interval after it, alike; on a graph row and on a
/// left menu row, which answers at the release. Left alone, the wait asks,
/// and so it does with a key held down from before it repeating in it: a
/// repeat is no key pressed.
#[test]
fn a_wait_for_a_name_asks_for_none_after_anything_in_it() {
    for (target, clicked) in [("row", "selected"), ("nav", "nav")] {
        let alone = format!("{target}-wait-alone");
        assert_eq!(
            trace(&alone),
            answered(&[(clicked, 2), ("renameAsked", 1)]),
            "{alone}"
        );
        assert_eq!(
            presses(&alone),
            format!("1[- {clicked}] 2[- {clicked} renameAsked]"),
            "{alone}"
        );
        let repeat = format!("{target}-wait-repeat");
        assert_eq!(
            trace(&repeat),
            answered(&[(clicked, 2), ("renameAsked", 1)]),
            "{repeat}"
        );
        assert_eq!(
            presses(&repeat),
            format!("1[- {clicked}] 2[- {clicked} renameAsked]"),
            "{repeat}"
        );
        let armed = if target == "row" {
            "graphArmed"
        } else {
            "navArmed"
        };
        for between in ["pane", "key", "acted", "letter", "shortcut"] {
            for drawn in ["turn", "held"] {
                let case = format!("{target}-wait-{between}-{drawn}");
                assert_eq!(trace(&case), answered(&[(clicked, 2)]), "{case}");
                let want = if between == "pane" {
                    format!("1[- {clicked}] 2[- {clicked} {armed}] 3[-]")
                } else {
                    format!("1[- {clicked}] 2[- {clicked}]")
                };
                assert_eq!(presses(&case), want, "{case}");
                let ran = if between == "shortcut" { "1" } else { "0" };
                assert_eq!(shortcuts(&case), ran, "{case}");
            }
        }
    }
}

/// A mouse's double-click begun on a row beside the boundary between the
/// graph column and the message column — the message's side or the lanes'
/// —, its second press drifted onto the boundary inside the double-click
/// distance: Qt Gui sends the boundary its double-click event, but the
/// double-click is the row's, which the boundary answers with nothing; the
/// column stays as it stood, and the row, which the second press never
/// reached, does nothing more than its first click did. Dealt in one turn or
/// with the window held past the interval before the second press, alike.
/// A double-click of the boundary's own after it lays the column out.
#[test]
fn a_double_click_begun_on_a_row_is_no_column_boundarys() {
    for side in ["right", "left"] {
        for drawn in ["turn", "held"] {
            let case = format!("divider-onto-{side}-{drawn}");
            assert_eq!(trace(&case), answered(&[("selected", 1)]), "{case}");
            assert_eq!(presses(&case), "1[- selected] 2[1]", "{case}");
            assert_eq!(qt_presses(&case), "1[0] 2[1]", "{case}");
            let then = format!("{case}-then");
            assert_eq!(
                trace(&then),
                answered(&[("selected", 1), ("divider", 1)]),
                "{then}"
            );
            assert_eq!(
                presses(&then),
                "1[- selected] 2[1] 3[-] 4[3 divider]",
                "{then}"
            );
            assert_eq!(qt_presses(&then), "1[0] 2[1] 3[0] 4[1]", "{then}");
        }
    }
}
