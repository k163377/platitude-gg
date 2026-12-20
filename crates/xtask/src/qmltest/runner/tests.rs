use super::super::files::TESTS;
use super::super::log::{Came, outcomes};
use super::{Whose, judged};

/// A runner that dies while its file is built leaves its reason on
/// stderr alone, and its red carries the last of it.
#[test]
fn a_red_runner_says_the_last_of_its_stderr() {
    let err: Vec<String> = (0..25).map(|n| format!("line {n}")).collect();
    let why = judged(
        "t.qml",
        &Whose::One("t.qml".to_string()),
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

/// A throw allowed for one test stands where that test said it and is a
/// red where another did (`verify::thrown::ALLOWED`), in a file's own process: on
/// its stderr and in its log.
#[test]
fn an_allowed_throw_stands_in_its_own_test_alone() {
    let status = exit_status(0);
    let green = "PASS   : qmltestrunner::DiffPress::cleanupTestCase()\nTotals: 1 passed\n";
    let throw = "file:///w/import/platitude/ui/DiffLineCell.qml:9: TypeError: Cannot call method \
                 'rectsOf' of undefined"
        .to_string();
    let own = Whose::One("tst_diffpress.qml".to_string());
    let stands = judged(
        "tst_diffpress.qml",
        &own,
        status,
        green.to_string(),
        std::slice::from_ref(&throw),
        "l.txt",
        "l.stderr.txt",
    );
    assert_eq!(stands, Ok(green.to_string()));
    // Said under a case in the log, as a throw mostly is: the file's own process's.
    let logged = format!("QWARN  : qmltestrunner::DiffPress::test_a() {throw}\n{green}");
    assert_eq!(
        judged(
            "tst_diffpress.qml",
            &own,
            status,
            logged.clone(),
            &[],
            "l.txt",
            "l.stderr.txt"
        ),
        Ok(logged.clone())
    );
    let other = Whose::One("tst_other.qml".to_string());
    judged(
        "tst_other.qml",
        &other,
        status,
        logged,
        &[],
        "l.txt",
        "l.stderr.txt",
    )
    .expect_err("another test's throw in its log");
    judged(
        "tst_other.qml",
        &other,
        status,
        green.to_string(),
        &[throw],
        "l.txt",
        "l.stderr.txt",
    )
    .expect_err("another test's throw");
}

/// In one process for every file, a throw allowed for one test stands where
/// that test said it — under its case, or while its items were built — and
/// is a red under another file's case or built for another file.
#[test]
fn an_allowed_throw_stands_in_its_own_test_alone_in_one_process() {
    let status = exit_status(0);
    let root = crate::tree::workspace_root();
    let hover = format!("{TESTS}/tst_graphhover.qml");
    let navfacts = format!("{TESTS}/tst_navfacts.qml");
    let carried = "file:///C:/w/import/platitude/ui/GraphRowDelegate.qml:9: TypeError: Property \
                   'carriedAt' of object QQmlListModel(0x1c8) is not a function";
    let log = format!(
        "PASS   : qmltestrunner::GraphHover::initTestCase()\n\
         QWARN  : qmltestrunner::GraphHover::test_x() {carried}\n\
         PASS   : qmltestrunner::GraphHover::cleanupTestCase()\n\
         PASS   : qmltestrunner::NavFacts::initTestCase()\n\
         QWARN  : qmltestrunner::NavFacts::test_x() {carried}\n\
         PASS   : qmltestrunner::NavFacts::cleanupTestCase()\n"
    );
    // Said while a file's items were built, under no case: the file the log names next.
    let together = Whose::cases(&root, &[hover.clone(), navfacts.clone()]);
    let built = |before: &str| {
        format!(
            "QWARN  : qmltestrunner::UnknownTestFunc() {carried}\n\
             PASS   : qmltestrunner::{before}::initTestCase()\n\
             PASS   : qmltestrunner::{before}::cleanupTestCase()\nTotals: 2 passed\n"
        )
    };
    let in_its_own = built("GraphHover");
    assert_eq!(
        judged(
            TESTS,
            &together,
            status,
            in_its_own.clone(),
            &[],
            "l.txt",
            "e.txt"
        ),
        Ok(in_its_own)
    );
    judged(
        TESTS,
        &together,
        status,
        built("NavFacts"),
        &[],
        "l.txt",
        "e.txt",
    )
    .expect_err("built for another file");
    // Under a case in one process for every file: the file whose case it is.
    let navfacts_said = format!("QWARN  : qmltestrunner::NavFacts::test_x() {carried}\n");
    let hover_said = log.replace(&navfacts_said, "");
    assert_eq!(
        judged(
            TESTS,
            &together,
            status,
            hover_said.clone(),
            &[],
            "l.txt",
            "e.txt"
        ),
        Ok(hover_said)
    );
    let why = judged(TESTS, &together, status, log.clone(), &[], "l.txt", "e.txt")
        .expect_err("under another file's case");
    assert!(why.contains("tst_navfacts.qml"), "{why}");
    let came = outcomes(&root, &[hover.clone(), navfacts.clone()], &log);
    assert_eq!(came[0], (hover, Came::Green), "{came:?}");
    assert!(
        matches!(&came[1], (test, Came::Red(line)) if *test == navfacts && line.contains("NavFacts")),
        "{came:?}"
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
        &Whose::One("t.qml".to_string()),
        status,
        log.to_string(),
        &[],
        "l.txt",
        "l.stderr.txt",
    );
    assert_eq!(quiet, Ok(log.to_string()));
    let why = judged(
        "t.qml",
        &Whose::One("t.qml".to_string()),
        status,
        log.to_string(),
        &[
            "file:///w/X.qml:3: ReferenceError: AppBackend is not defined".to_string(),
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
    assert!(
        judged(
            "t.qml",
            &Whose::One("t.qml".to_string()),
            status,
            logged,
            &[],
            "l.txt",
            "l.stderr.txt"
        )
        .is_err()
    );
    // A log that fails is red whatever its runner exited with.
    let failed = format!("{log}FAIL!  : qmltestrunner::NavFacts::test_x() no\n");
    judged(
        "t.qml",
        &Whose::One("t.qml".to_string()),
        status,
        failed,
        &[],
        "l.txt",
        "l.stderr.txt",
    )
    .expect_err("a FAIL!");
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
        &Whose::One("t.qml".to_string()),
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
        &Whose::One("t.qml".to_string()),
        exit_status(0),
        "PASS   : qmltestrunner::NavFacts::cleanupTestCase()\nTotals: 1 passed\n".to_string(),
        &[format!("qt.qml.invalidOverride: {words}")],
        "l.txt",
        "l.stderr.txt",
    )
    .expect_err("a name taken over, said on stderr");
    assert!(why.contains("GitWaitDialog.qml"), "{why}");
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
