use super::super::files::TESTS;
use super::{Came, case_names, outcomes, short_of, unfinished_in};

/// A log as one runner over several files writes it: two files finish, the third
/// does not compile, and the fourth is never reached.
#[test]
fn a_log_says_each_file_in_the_order_it_names_them() {
    let root = crate::tree::workspace_root();
    let tests = vec![
        format!("{TESTS}/tst_graphrowwalk.qml"),
        format!("{TESTS}/tst_graphhover.qml"),
        format!("{TESTS}/tst_handwatch.qml"),
        format!("{TESTS}/tst_navfacts.qml"),
    ];
    let [walk, hover, hand] = ["GraphRowWalk", "GraphHover", "HandWatch"];
    for (test, case) in tests.iter().zip([walk, hover, hand]) {
        assert_eq!(
            case_names(&root.join(test)),
            [case],
            "the case these lines speak for"
        );
    }
    let log = format!(
        "********* Start testing of qmltestrunner *********\n\
         Config: Using QtTest library 6.12.0, Qt 6.12.0\n\
         PASS   : qmltestrunner::{hover}::initTestCase()\n\
         PASS   : qmltestrunner::{hover}::cleanupTestCase()\n\
         PASS   : qmltestrunner::{hand}::initTestCase()\n\
         QDEBUG : qmltestrunner::{hand}::test_x() said: qmltestrunner::{walk}::y\n\
         PASS   : qmltestrunner::{hand}::cleanupTestCase()\n\
         QWARN  : qmltestrunner::tst_graphrowwalk::compile() \n\
         \x20   tst_graphrowwalk.qml: Cannot install element 'X' into protected module 'QtQuick' version '6'\n\
         FAIL!  : qmltestrunner::tst_graphrowwalk::compile() Cannot install element 'X' into protected module 'QtQuick' version '6'\n\
         Totals: 4 passed, 1 failed, 0 skipped, 0 blacklisted, 5ms\n"
    );
    let said = outcomes(&root, &tests, &log);
    assert_eq!(
        said,
        vec![
            (tests[1].clone(), Came::Green),
            (tests[2].clone(), Came::Green),
            (
                tests[0].clone(),
                Came::Red(
                    "FAIL!  : qmltestrunner::tst_graphrowwalk::compile() Cannot install \
                     element 'X' into protected module 'QtQuick' version '6'"
                        .to_string()
                )
            ),
            (tests[3].clone(), Came::Unmentioned),
        ],
        "{log}"
    );
    // A case opened and not closed is a file that fell short.
    let cut = log.replace(
        &format!("PASS   : qmltestrunner::{hand}::cleanupTestCase()\n"),
        "",
    );
    assert_eq!(
        outcomes(&root, &tests[2..3], &cut),
        vec![(
            tests[2].clone(),
            Came::Red(format!("{hand} never finished"))
        )]
    );
}

/// A loop QML said under a case is that case's red though every case
/// passed (`verify::loops`); a warning that is neither a loop nor a throw
/// (`verify::thrown`) is not.
#[test]
fn a_loop_said_under_a_case_is_its_files_red() {
    let root = crate::tree::workspace_root();
    let test = format!("{TESTS}/tst_navfacts.qml");
    let looped = "QWARN  : qmltestrunner::NavFacts::test_x() \
                  file:///C:/w/import/platitude/ui/NavSections.qml:162:5: QML NavList: Binding \
                  loop detected for property \"topMargin\":";
    let log = format!(
        "PASS   : qmltestrunner::NavFacts::initTestCase()\n\
         {looped}\n\
         PASS   : qmltestrunner::NavFacts::cleanupTestCase()\n"
    );
    assert_eq!(
        outcomes(&root, std::slice::from_ref(&test), &log),
        vec![(test.clone(), Came::Red(looped.to_string()))]
    );
    let quiet = log.replace(
        looped,
        "QWARN  : qmltestrunner::NavFacts::test_x() qrc:/x.qml:1: Unable to assign [undefined] to int",
    );
    assert_eq!(
        outcomes(&root, std::slice::from_ref(&test), &quiet),
        vec![(test, Came::Green)]
    );
}

/// Every case of a file is owed, and an opened case is not a finished
/// one.
#[test]
fn a_case_left_part_way_is_read_as_one_the_run_never_finished() {
    let root = crate::tree::workspace_root();
    let four = format!("{TESTS}/tst_refstack.qml");
    let whole: String = case_names(&root.join(&four))
        .iter()
        .map(|case| format!("PASS   : qmltestrunner::{case}::cleanupTestCase()\n"))
        .collect();
    assert!(unfinished_in(&whole, &four, &root).is_empty(), "{whole}");

    // The same run with the last case opened and not closed.
    let part = whole.replace(
        "PASS   : qmltestrunner::RefChipReading::cleanupTestCase()\n",
        "PASS   : qmltestrunner::RefChipReading::initTestCase()\n",
    );
    assert_eq!(
        unfinished_in(&part, &four, &root),
        [format!("{four} :: RefChipReading")],
        "started is not finished"
    );
    assert_eq!(
        unfinished_in("", &four, &root).len(),
        4,
        "and a log that says nothing owes all four"
    );
}

#[test]
fn a_run_short_of_its_cases_says_how_many_and_which() {
    let root = crate::tree::workspace_root();
    let tests = vec![format!("{TESTS}/tst_navfacts.qml")];
    let whole = "PASS   : qmltestrunner::NavFacts::cleanupTestCase()\n";
    assert!(short_of(&root, &tests, whole).is_ok());
    let why = short_of(&root, &tests, "").expect_err("nothing ran");
    assert!(
        why.contains("1 case(s) the run never finished") && why.contains("NavFacts"),
        "{why}"
    );
}
