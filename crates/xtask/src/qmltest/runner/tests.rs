use super::super::files::TESTS;
use super::super::log::{Came, outcomes};
use super::judged;

/// A runner that dies while its file is built leaves its reason on
/// stderr alone, and its red carries the last of it.
#[test]
fn a_red_runner_says_the_last_of_its_stderr() {
    let err: Vec<String> = (0..25).map(|n| format!("line {n}")).collect();
    let why = judged(
        "t.qml",
        exit_status(1),
        String::new(),
        &err,
        "l.txt",
        "e.txt",
    )
    .expect_err("a runner that failed");
    assert!(
        why.contains("line 24") && !why.contains("line 4\n"),
        "{why}"
    );
}

/// A green log is a red for a loop it holds or the stderr beside it holds
/// (said while the file's items were built, before QtTest's log began).
#[test]
fn a_loop_in_the_log_or_on_stderr_turns_a_green_runner_red() {
    let status = exit_status(0);
    let log = "PASS   : qmltestrunner::NavFacts::cleanupTestCase()\nTotals: 1 passed\n";
    let looped = "file:///w/import/platitude/ui/NavSections.qml:162:5: QML NavList: Binding loop \
                  detected for property \"topMargin\":"
        .to_string();
    let quiet = judged(
        "t.qml",
        status,
        log.to_string(),
        &[],
        "l.txt",
        "l.stderr.txt",
    );
    assert_eq!(quiet, Ok(log.to_string()));
    let why = judged(
        "t.qml",
        status,
        log.to_string(),
        &[
            "file:///w/X.qml:3:5: Unable to assign [undefined] to int".to_string(),
            looped,
        ],
        "l.txt",
        "l.stderr.txt",
    )
    .expect_err("a loop said on stderr");
    assert!(why.contains("NavSections.qml"), "{why}");
    let logged = format!(
        "{log}QWARN  : qmltestrunner::NavFacts::test_x() qrc:/a/B.qml:9:1: QML ListView: \
         possible QQuickItem::polish() loop\n"
    );
    assert!(judged("t.qml", status, logged, &[], "l.txt", "l.stderr.txt").is_err());
    // A log that fails is red whatever its runner exited with.
    let failed = format!("{log}FAIL!  : qmltestrunner::NavFacts::test_x() no\n");
    judged("t.qml", status, failed, &[], "l.txt", "l.stderr.txt").expect_err("a FAIL!");
}

/// A menu row with no part (`verify::gaps`) is a red the way a loop is:
/// said under a case, that case's; said anywhere in a green file's log or
/// on its stderr, the file's.
#[test]
fn a_menu_row_with_no_part_is_a_red_like_a_loop() {
    let root = crate::tree::workspace_root();
    let test = format!("{TESTS}/tst_menulines.qml");
    let gap = "QWARN  : qmltestrunner::MenuDrawnOffTheAnswer::test_x() MenuLines: a row with no \
               part: pull";
    let log = format!(
        "PASS   : qmltestrunner::MenuDrawnOffTheAnswer::initTestCase()\n\
         {gap}\n\
         PASS   : qmltestrunner::MenuDrawnOffTheAnswer::cleanupTestCase()\n"
    );
    assert_eq!(
        outcomes(&root, std::slice::from_ref(&test), &log),
        vec![(test, Came::Red(gap.to_string()))]
    );
    let status = exit_status(0);
    let green =
        "PASS   : qmltestrunner::MenuDrawnOffTheAnswer::cleanupTestCase()\nTotals: 1 passed\n";
    let why = judged(
        "t.qml",
        status,
        green.to_string(),
        &[
            "qrc:/qt/qml/platitude/ui/MenuLines.qml:128: MenuLines: a row with no part: pull"
                .to_string(),
        ],
        "l.txt",
        "l.stderr.txt",
    )
    .expect_err("a gap said on stderr");
    assert!(why.contains("pull"), "{why}");
}

/// A name a type takes from its base type is said while the type loads,
/// before any case: on the runner's stderr, or under the case that loads it.
#[test]
fn a_name_taken_from_a_base_type_is_a_red_like_a_loop() {
    let root = crate::tree::workspace_root();
    let test = format!("{TESTS}/tst_navfacts.qml");
    let words = "file:///w/import/platitude/ui/GitWaitDialog.qml:41:12: Duplicate signal name: \
                 invalid override of property change signal or superclass signal";
    let said = format!("QWARN  : qmltestrunner::NavFacts::test_x() {words}");
    let log = format!(
        "PASS   : qmltestrunner::NavFacts::initTestCase()\n\
         {said}\n\
         PASS   : qmltestrunner::NavFacts::cleanupTestCase()\n"
    );
    assert_eq!(
        outcomes(&root, std::slice::from_ref(&test), &log),
        vec![(test, Came::Red(said))]
    );
    let why = judged(
        "t.qml",
        exit_status(0),
        "PASS   : qmltestrunner::NavFacts::cleanupTestCase()\nTotals: 1 passed\n".to_string(),
        &[format!("qt.qml.invalidOverride: {words}")],
        "l.txt",
        "l.stderr.txt",
    )
    .expect_err("a name taken over, said on stderr");
    assert!(why.contains("GitWaitDialog.qml"), "{why}");
}

/// What QML throws is a red like a loop (`verify::thrown`), under any case
/// and while a file's items are built.
#[test]
fn a_throw_is_a_red_like_a_loop() {
    let root = crate::tree::workspace_root();
    let test = format!("{TESTS}/tst_navfacts.qml");
    let threw = "file:///w/import/platitude/ui/CodeChip.qml:12: TypeError: Cannot read property \
                 'name' of undefined";
    let said = format!("QWARN  : qmltestrunner::NavFacts::test_x() {threw}");
    let green = "PASS   : qmltestrunner::NavFacts::cleanupTestCase()\nTotals: 1 passed\n";
    let log = format!("PASS   : qmltestrunner::NavFacts::initTestCase()\n{said}\n{green}");
    assert_eq!(
        outcomes(&root, std::slice::from_ref(&test), &log),
        vec![(test, Came::Red(said))]
    );
    for (text, err) in [(log.as_str(), None), (green, Some(threw.to_string()))] {
        let err: Vec<String> = err.into_iter().collect();
        let why = judged(
            "t.qml",
            exit_status(0),
            text.to_string(),
            &err,
            "l.txt",
            "l.stderr.txt",
        )
        .expect_err("a throw");
        assert!(why.contains("CodeChip.qml:12"), "{why}");
    }
}

#[cfg(windows)]
fn exit_status(code: u32) -> std::process::ExitStatus {
    use std::os::windows::process::ExitStatusExt;
    std::process::ExitStatus::from_raw(code)
}

#[cfg(unix)]
fn exit_status(code: u32) -> std::process::ExitStatus {
    use std::os::unix::process::ExitStatusExt;
    std::process::ExitStatus::from_raw((code as i32) << 8)
}
