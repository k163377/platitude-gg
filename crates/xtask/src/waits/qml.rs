//! The QML rules, by [`Kind`].
//!
//! A QML file of a crate's tests — a `tst_*.qml` file, a scene the
//! app's `presses` tests run, a stub — and the script libraries the tests
//! import, where the runner holds one budget: a
//! `wait(ms)` spent in place of an answer, a `tryCompare` / `tryVerify`
//! given a deadline of its own, a rendering or polish wait whose
//! verdict nobody reads, and a clock of the test's own ([`TEST_SPANS`]).
//!
//! The app's harness has no runner: its beats all come from the one type
//! that names the cadence, and the run's own clock is its budget, the way
//! `crate::wait` is this runner's. What is named is a span of time a file
//! spelled for itself ([`SPANS`]), a count of milliseconds it keeps
//! ([`keeps_a_count`]), frames it counts for itself ([`counts_frames`])
//! and a count of its own beats held against a number (`super::beats`).

use super::source::{self, Lang, Purpose, has_token, line_of};
use super::{Candidate, Exception, Finding};

/// The waits that answer with a bool, which a test has to read: a false
/// left unread is a paint that never happened, read as one that did.
const ANSWERED_WAITS: [&str; 2] = ["waitForRendering(", "waitForItemPolished("];

/// A QtTest file's `wait(ms)` stands as a floor of real time alone: the
/// runner has no retry for it to pace, and what must not come — or must
/// not go — is read off the state that would bring it (a timer not
/// running, nothing deciding, the turn after the calls put off), which a
/// wait of its length passes on a late machine.
const TEST_WAIT: (Purpose, &str) = (
    Purpose::Timed,
    "what must not come is read off the state that would bring it, not waited out",
);

/// The QtTest calls that take a timeout, and which argument it is.
const OWN_DEADLINES: [(&str, usize); 2] = [("tryCompare(", 4), ("tryVerify(", 2)];

/// A span of time spelled in the file itself: a `Timer` whatever its
/// `interval` says (unspelled, Qt's default second), an animation's
/// `duration`, and `Date` — a second clock beside the run's own
/// (`PerfProbe.clockMs`). `SampleTimer`, the harness's one cadence, is
/// held out ([`spelled`]).
const SPANS: [&str; 4] = ["Timer", "duration:", "Date.now(", "new Date("];

/// A test's spans of its own: a `Timer` (a sampler between two looks, a
/// pace of the test's own) and `Date` (a wall clock spun or read). A
/// `duration:` there is a fixture's — an animation's length, a command
/// row's words — which nothing in the test waits on without a `tryVerify`
/// under the runner's budget.
const TEST_SPANS: [&str; 3] = ["Timer", "Date.now(", "new Date("];

/// Which rules a QML file is read by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// A QtTest file: the runner stands behind every wait in it.
    Test,
    /// The app's automation harness (`src/auto`): no runner, and the
    /// beat is the product's own event loop.
    Harness,
}

/// Judges one QML file by the rules of its [`Kind`].
pub(super) fn scan(file: &str, text: &str, kind: Kind) -> (Vec<Finding>, Vec<Exception>) {
    let code = source::code_view(text, Lang::Qml);
    let chars: Vec<char> = code.chars().collect();
    let mut candidates = Vec::new();
    // What the lexical reading could not settle is not passed: the rest of the file is unread, and said so.
    if let Some((line, _)) = source::unread(text, Lang::Qml) {
        candidates.push(Candidate {
            first: line,
            last: line,
            shown: line,
            rule: "unread",
            only: None,
        });
    }
    if kind == Kind::Harness {
        candidates.extend(super::beats::beats(text));
    }
    for (at, line) in code.lines().enumerate() {
        let number = at + 1;
        let mut named = |rule, only| {
            candidates.push(Candidate {
                first: number,
                last: number,
                shown: number,
                rule,
                only,
            });
        };
        if has_token(line, "wait(") || has_token(line, "sleep(") {
            named("sleep", (kind == Kind::Test).then_some(TEST_WAIT));
        }
        // A test's own clock is a span of time too: a `Timer` sampling
        // what a signal would say, a wall clock spun to cut a build.
        let spans: &[&str] = if kind == Kind::Harness {
            &SPANS
        } else {
            &TEST_SPANS
        };
        if spans.iter().any(|span| spelled(line, span)) {
            named("clock", None);
        }
        if kind == Kind::Harness {
            if keeps_a_count(line) {
                named("elapsed", None);
            }
            if counts_frames(file, line) {
                named("frames", None);
            }
        }
    }
    if kind == Kind::Harness {
        candidates.sort_by_key(|c| c.first);
        let (mut findings, exceptions) = source::judged(file, text, &code, candidates);
        // Allowed structure, not a span of time: no marker lets these stand.
        findings.extend(super::stages::findings(file, text));
        return (findings, exceptions);
    }
    for name in ANSWERED_WAITS {
        for call in calls(&code, name) {
            if unread_call(&chars, &call) {
                candidates.push(Candidate {
                    first: call.first,
                    last: call.last,
                    shown: call.first,
                    rule: "ignored",
                    only: None,
                });
            }
        }
    }
    for (name, position) in OWN_DEADLINES {
        for call in calls(&code, name) {
            // `undefined` in the timeout's seat is how a message is passed
            // without one: the runner's own budget stands.
            let own = call
                .args
                .get(position - 1)
                .map(|arg| arg.trim())
                .is_some_and(|arg| !arg.is_empty() && arg != "undefined");
            if own {
                candidates.push(Candidate {
                    first: call.first,
                    last: call.last,
                    shown: call.first,
                    rule: "deadline",
                    only: None,
                });
            }
        }
    }
    candidates.sort_by_key(|c| c.first);
    source::judged(file, text, &code, candidates)
}

/// Whether `line` spells `span`. A bare name is a type, and counts only
/// where an object of it is built — followed by `{`, or ending the line
/// (the brace on the next) — and not after a word character, which is
/// the whole of what tells `SampleTimer {` from `Timer {`. A name with its
/// own punctuation (`duration:`, `Date.now(`) counts wherever it stands.
fn spelled(line: &str, span: &str) -> bool {
    if !span.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return has_token(line, span);
    }
    let mut from = 0;
    while let Some(found) = line[from..].find(span) {
        let at = from + found;
        from = at + span.len();
        let after_a_word = at > 0 && is_word(line[..at].chars().last());
        let rest = line[from..].trim_start();
        if !after_a_word && (rest.starts_with('{') || rest.is_empty()) {
            return true;
        }
    }
    false
}

/// Whether `line` keeps a count of milliseconds by adding a beat onto
/// it. Keeping one at all is reading the clock; what it is used for is
/// the marker's to say.
fn keeps_a_count(line: &str) -> bool {
    line.split_once("+=")
        .is_some_and(|(_, added)| has_token(added, "interval"))
}

/// The files that count the window's frames or polish passes for everyone
/// else: the one boundary a wait on a layout stands on is `Awaited`'s count
/// of polish passes, read through `StageTimer.still` / `laidOutSince`; the
/// harness feeds the frames the pictures wait out, the shot driver reads
/// them for the ceiling's line, and the perf drivers measure them.
const FRAME_KEEPERS: [&str; 5] = [
    "Awaited.qml",
    "WindowHarness.qml",
    "AutoShotDriver.qml",
    "PagePerfDriver.qml",
    "WindowPerfDriver.qml",
];

/// Whether `line` counts frames or polish passes of its own —
/// `frameSwapped`, `framesSwapped`, the window's `frameCounter`, its
/// `afterAnimating` and `afterSynchronizing`, `Awaited`'s `polishes` —
/// outside the files that keep the count for everyone: a layout wait
/// written again, in place of `StageTimer.still` / `laidOutSince`.
fn counts_frames(file: &str, line: &str) -> bool {
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    !FRAME_KEEPERS.contains(&name)
        && [
            "frameSwapped",
            "onFrameSwapped",
            "framesSwapped",
            "frameCounter",
            "afterAnimating",
            "onAfterAnimating",
            "afterSynchronizing",
            "onAfterSynchronizing",
            "polishes",
        ]
        .iter()
        .any(|word| has_token(line, word))
}

/// One call of a name looked for, read off the whole code view rather
/// than one line, since a call may wrap across lines.
struct Call {
    /// The index of the name's first character.
    start: usize,
    /// The index of the `)`, absent for a call never closed.
    close: Option<usize>,
    /// The lines it opens and closes on.
    first: usize,
    last: usize,
    /// Its arguments, split at the commas of its own level.
    args: Vec<String>,
}

/// Whether `call`'s answer reaches nobody: it stands as a statement of
/// its own, with nothing but a receiver (`case.`) before it and nothing
/// but a `;` or a closing brace after it.
fn unread_call(chars: &[char], call: &Call) -> bool {
    let mut at = call.start;
    while at > 0 && (is_word(Some(chars[at - 1])) || chars[at - 1] == '.') {
        at -= 1;
    }
    if !crate::lex::opens_a_statement(chars, at) {
        return false;
    }
    // A call left open reads as one nobody closed around, either.
    let Some(close) = call.close else {
        return true;
    };
    let ends_the_line = chars[close + 1..]
        .iter()
        .take_while(|c| **c != '\n')
        .all(|c| c.is_whitespace() || matches!(c, ';' | '}'));
    // What continues an expression cannot begin a statement, so a line
    // the call ends may still be a line the next one reads.
    let continued = chars[close + 1..]
        .iter()
        .find(|c| !c.is_whitespace())
        .is_some_and(|c| matches!(c, '.' | '?' | ':' | '&' | '|' | '='));
    ends_the_line && !continued
}

/// Every call of `name` in the code view. A call that is never closed is
/// the last one read: past an unclosed `(` nothing parses.
fn calls(code: &str, name: &str) -> Vec<Call> {
    let chars: Vec<char> = code.chars().collect();
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(hit) = code[from..].find(name) {
        let at = from + hit;
        from = at + name.len();
        if at > 0 && is_word(code[..at].chars().last()) {
            continue;
        }
        let start = code[..at].chars().count();
        let open = code[..from].chars().count() - 1;
        let closed = arguments(&chars, open);
        let ends_at = closed
            .as_ref()
            .map_or(chars.len().saturating_sub(1), |(close, _)| *close);
        let unclosed = closed.is_none();
        found.push(Call {
            start,
            close: closed.as_ref().map(|(close, _)| *close),
            first: line_of(&chars, open),
            last: line_of(&chars, ends_at),
            args: closed.map_or_else(Vec::new, |(_, args)| args),
        });
        if unclosed {
            break;
        }
    }
    found
}

fn is_word(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_alphanumeric() || c == '_')
}

/// The arguments between the `(` at `open` and its `)`, split at the
/// commas that are not inside a nested `()` / `[]` / `{}`; `None` when
/// the call is never closed.
fn arguments(chars: &[char], open: usize) -> Option<(usize, Vec<String>)> {
    let mut depth = 0usize;
    let mut args = vec![String::new()];
    for (i, c) in chars.iter().enumerate().skip(open) {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((i, args));
                }
            }
            ',' if depth == 1 => {
                args.push(String::new());
                continue;
            }
            _ => {}
        }
        if i > open {
            args.last_mut()?.push(*c);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{Kind, scan};

    fn found(text: &str) -> Vec<(usize, &'static str)> {
        let (findings, _) = scan("tst_x.qml", text, Kind::Test);
        findings.iter().map(|f| (f.line, f.rule)).collect()
    }

    /// The same, by the harness's rules.
    fn harness(text: &str) -> Vec<(usize, &'static str)> {
        let (findings, _) = scan("src/auto/WindowPerfDriver.qml", text, Kind::Harness);
        findings.iter().map(|f| (f.line, f.rule)).collect()
    }

    #[test]
    fn a_wait_in_milliseconds_is_a_sleep_and_the_answered_waits_are_not() {
        let text = "\
wait(50)
waitForRendering(item)
verify(waitForRendering(item), \"painted\")
tryVerify(() => item.done)
";
        assert_eq!(found(text), vec![(1, "sleep"), (2, "ignored")]);
    }

    /// A wait on the line under a bare `if (…)` or `else`, or on the condition's own line, is a statement of its
    /// own: its answer reaches nobody.
    #[test]
    fn a_wait_under_a_bare_condition_or_an_else_is_a_statement_of_its_own() {
        let text = "\
if (ok)
    waitForRendering(item)
else
    waitForRendering(item)
if (ok) waitForRendering(item)
";
        assert_eq!(
            found(text),
            vec![(2, "ignored"), (4, "ignored"), (5, "ignored")]
        );
    }

    #[test]
    fn an_answered_wait_called_on_the_case_is_still_unread() {
        let text = "\
testCase.waitForRendering(item)
const ok = waitForRendering(item)
if (!waitForRendering(item)) fail(\"no paint\")
";
        assert_eq!(found(text), vec![(1, "ignored")]);
    }

    #[test]
    fn a_timeout_of_the_tests_own_is_a_deadline_and_the_runners_is_not() {
        let text = "\
tryCompare(card, \"opened\", true)
tryCompare(card, \"opened\", true, 1000)
tryVerify(() => root.n !== -1, 1000, \"reported, once the (double) window closes\")
tryVerify(() => root.n !== -1,
          \"a message with, a comma\")
tryVerify(() => root.n !== -1, undefined, \"the runner's own budget\")
";
        assert_eq!(found(text), vec![(2, "deadline"), (3, "deadline")]);
    }

    #[test]
    fn a_wrapped_answered_wait_is_read_across_the_lines_it_spans() {
        let text = "\
waitForRendering(
    item,
    500)
const painted =
    waitForRendering(item)
verify(waitForRendering(
    item), \"painted\")
if (!waitForItemPolished(
        item)) fail(\"no polish\")
";
        assert_eq!(
            found(text),
            vec![(1, "ignored")],
            "the answer is read where the expression around it stands, however it wrapped"
        );
    }

    #[test]
    fn a_marker_above_a_wrapped_wait_covers_the_whole_call() {
        let text = "\
// waits(timed): the paint is the product's own, and the bound is a floor
waitForRendering(
    item,
    500)
";
        let (findings, exceptions) = scan("tst_x.qml", text, Kind::Test);
        assert!(findings.is_empty(), "{findings:?}");
        assert_eq!(exceptions.len(), 1);
    }

    #[test]
    fn a_regex_literal_hides_nothing_behind_it() {
        let text = "\
const bare = /'/
wait(50)
";
        assert_eq!(
            found(text),
            vec![(2, "sleep")],
            "the quote in the pattern opens no string"
        );
    }

    #[test]
    fn a_marker_above_the_line_lets_it_stand() {
        let text = "\
// The double-click window is the product's own, read off the style hints.
// waits(timed): the window is Qt's, and the bound is a floor no load can break
tryVerify(() => root.n !== -1, Qt.styleHints.mouseDoubleClickInterval * 2)
";
        let (findings, exceptions) = scan("tst_x.qml", text, Kind::Test);
        assert!(findings.is_empty(), "{findings:?}");
        assert_eq!(exceptions.len(), 1);
    }

    /// A test's `wait(ms)` stands on a floor of real time and nothing else: a "must not come" waited out under any
    /// other marker is named, and the marker is not left over as one that covers nothing.
    #[test]
    fn a_tests_wait_stands_as_timed_alone() {
        let floor = "\
// waits(timed): the platform's double-click window, a floor no load can break
wait(Qt.styleHints.mouseDoubleClickInterval + 50)
";
        let (findings, exceptions) = scan("tst_x.qml", floor, Kind::Test);
        assert!(findings.is_empty(), "{findings:?}");
        assert_eq!(exceptions.len(), 1);
        let quiet = "\
// waits(paced): the subject is a card that must **not** come, so the wait is its rest.
wait(Metrics.tipDelayMs * 2)
";
        let (findings, exceptions) = scan("tst_x.qml", quiet, Kind::Test);
        assert_eq!(
            findings
                .iter()
                .map(|f| (f.line, f.rule))
                .collect::<Vec<_>>(),
            vec![(2, "sleep")]
        );
        assert!(
            findings[0]
                .excerpt
                .contains("stands as `timed` alone, not `paced`"),
            "{findings:?}"
        );
        assert!(exceptions.is_empty(), "{exceptions:?}");
    }

    #[test]
    fn the_harness_cadence_spells_no_span_and_a_timer_of_its_own_does() {
        let text = "\
SampleTimer {
    running: Harness.autoAct === \"tip\"
}
Timer {
    id: watchdog
    interval: Math.max(Harness.autoWatchdogMs, 1)
}
Timer {
}
NumberAnimation {
    duration: 12000
}
Timer
{
}
";
        assert_eq!(
            harness(text),
            vec![(4, "clock"), (8, "clock"), (11, "clock"), (13, "clock")],
            "the cadence has a name; a timer that spells none of its own still holds Qt's second, \
             and a brace on the next line builds the same object"
        );
    }

    #[test]
    fn the_harness_names_the_clock_it_keeps_and_not_the_runs_own() {
        let text = "\
Harness.report(\"perf_begin clock_ms=\" + PerfProbe.clockMs())
acts.at = Date.now()
Harness.report(\"wait=\" + (Date.now() - acts.at))
timer.waited += timer.interval
timer.done++
";
        assert_eq!(
            harness(text),
            vec![(2, "clock"), (3, "clock"), (4, "elapsed")],
            "the run's own clock is the harness's budget; a second origin and a kept count are not"
        );
    }

    /// A test's own clock: a `Timer` samples between two looks what a
    /// signal says as it changes, and a wall clock spun cuts a build where
    /// the machine's speed says. A `SignalSpy` hears every change.
    #[test]
    fn a_tests_own_timer_and_wall_clock_are_named() {
        let text = "\
Timer {
    interval: 16
}
const until = Date.now() + 60
const at = new Date()
SignalSpy {
}
";
        assert_eq!(found(text), vec![(1, "clock"), (4, "clock"), (5, "clock")]);
        let marked =
            "// waits(ceiling): names a run that hangs\nTimer {\n    interval: 120000\n}\n";
        assert_eq!(found(marked), vec![], "a marker says why one stands");
    }

    #[test]
    fn the_qtest_rules_and_the_harness_rules_do_not_reach_into_each_other() {
        let fixture = "NumberAnimation {\n    duration: 50\n}\ncount += interval\n";
        assert_eq!(
            found(fixture),
            vec![],
            "a fixture's length and a count of its own are a QtTest file's: judged on its calls"
        );
        let calls = "tryCompare(card, \"opened\", true, 1000)\nwaitForRendering(item)\n";
        assert_eq!(
            harness(calls),
            vec![],
            "the harness has no runner to hold a budget for it"
        );
        assert_eq!(
            harness("wait(50)\n"),
            vec![(1, "sleep")],
            "a stretch of clock spent in place of an answer is neither one's to keep"
        );
    }

    #[test]
    fn a_marker_over_a_harness_beat_names_what_it_is_for() {
        let text = "\
// waits(ceiling): the run that stops answering is ended here and nowhere else
Timer {
    id: watchdog
    interval: Math.max(Harness.autoWatchdogMs, 1)
}
";
        let (findings, exceptions) = scan("src/auto/WindowPerfDriver.qml", text, Kind::Harness);
        assert!(findings.is_empty(), "{findings:?}");
        assert_eq!(exceptions.len(), 1);
    }

    /// A verb counting the window's frames or polish passes for itself is a
    /// layout wait written again; the count lives in `Awaited`, read through
    /// `StageTimer.still` / `laidOutSince`.
    #[test]
    fn a_frame_count_of_a_verbs_own_is_named_and_the_keepers_are_not() {
        let text = "\
Item {
    property int framesSwapped: 0
    function laid() { return acts.framesSwapped >= wanted }
    function drawn() { return window.frameCounter > before }
    function passed() { return Awaited.polishes > mark }
    Connections { target: window; function onAfterAnimating() { acts.passes++ } }
}
";
        let (findings, _) = scan("src/auto/AutoActFooVerbs.qml", text, Kind::Harness);
        assert_eq!(
            findings
                .iter()
                .map(|f| (f.line, f.rule))
                .collect::<Vec<_>>(),
            vec![
                (2, "frames"),
                (3, "frames"),
                (4, "frames"),
                (5, "frames"),
                (6, "frames"),
                (5, "awaited")
            ]
        );
        for keeper in ["Awaited.qml", "WindowHarness.qml", "AutoShotDriver.qml"] {
            let (findings, _) = scan(&format!("src/auto/{keeper}"), text, Kind::Harness);
            assert!(findings.is_empty(), "{keeper}: {findings:?}");
        }
    }
}
