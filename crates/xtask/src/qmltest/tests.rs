//! `qmltest`'s own tests, in a file of their own (structure.md §分割).

use super::{
    Came, FAILED, KEPT, LITTER_AGE, MANIFEST, Manifest, Ran, Setup, TESTS, Whose,
    beyond_the_newest, case_names, copy_module, environment, failed_root, first_break,
    in_the_files_order, judged, keep, litter, manifest, outcomes, reported_paths, run_each,
    short_of, sweep, tests_in, together_verdict, unfinished_in,
};
use crate::yard::Yard;
use std::ffi::OsString;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// A red run's staging directory goes under [`FAILED`] whole, its log
/// beside a manifest that says how its runner ended; of the kept runs,
/// the sweep leaves the newest.
#[test]
fn a_red_run_is_kept_with_its_manifest_and_only_the_newest_stand() {
    let root = Yard::new("qmltest-kept");
    let work = "target/qmltest/4242";
    let staged = root.join(work);
    std::fs::create_dir_all(staged.join("import").join("platitude")).expect("a staged tree");
    let log = "Config: Using QtTest library 6.12.0\n\
               FAIL!  : qmltestrunner::tst_x::compile() Cannot install element 'X'\n";
    std::fs::write(staged.join("tst_x.txt"), log).expect("the runner's log");
    let import = staged.join("import");
    let path = OsString::new();
    let setup = Setup {
        root: &root,
        work,
        import: &import,
        path: &path,
        runner: Path::new("qmltestrunner"),
    };
    let runs = [Ran {
        input: format!("{TESTS}/tst_x.qml"),
        log: "tst_x.txt".to_string(),
        ended: "exit code: 1".to_string(),
    }];
    let tests = [format!("{TESTS}/tst_x.qml")];
    let dir = keep(&setup, &tests, "suite", &runs, "1793102832-4242").expect("kept");
    let group = root.join(failed_root()).join(FAILED).join("suite");
    assert_eq!(dir, group.join("1793102832-4242"));
    assert!(!staged.exists(), "moved, not copied");
    assert_eq!(
        std::fs::read_to_string(dir.join("tst_x.txt")).expect("the log"),
        log
    );
    assert!(dir.join("import").join("platitude").is_dir(), "the tree");
    let said = std::fs::read_to_string(dir.join(MANIFEST)).expect("the manifest");
    for part in [
        "qt (log)   Config: Using QtTest library 6.12.0",
        &format!("{TESTS}/tst_x.qml -> tst_x.txt: exit code: 1"),
        &format!("{TESTS}/tst_x.qml  red    FAIL!  : qmltestrunner::tst_x::compile()"),
        "(not on the PATH below; started by name)",
    ] {
        assert!(said.contains(part), "{part:?} is not in:\n{said}");
    }

    for older in 0..KEPT {
        std::fs::create_dir_all(group.join(format!("17931028{older:02}-1")))
            .expect("an older kept run");
    }
    let selected = root.join(failed_root()).join(FAILED).join("selected");
    for newer in 0..KEPT + 2 {
        std::fs::create_dir_all(selected.join(format!("17932028{newer:02}-1")))
            .expect("a newer selected run");
    }
    sweep(&root);
    assert_eq!(std::fs::read_dir(selected).unwrap().count(), KEPT);
    let mut left: Vec<String> = std::fs::read_dir(group)
        .expect("the kept runs")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left.len(), KEPT, "{left:?}");
    assert_eq!(left[0], "1793102801-1", "the oldest went: {left:?}");
    assert!(left.contains(&"1793102832-4242".to_string()), "{left:?}");
}

/// The one-process run's red names where that run broke and keeps its
/// own words, and says what it does not establish.
#[test]
fn a_red_one_process_run_names_where_it_broke() {
    let said = "FAIL!  : qmltestrunner::Ink::test_a_mark_is_owed_once()";
    let files = vec![
        ("tests/qml/tst_hashplate.qml".to_string(), Came::Green),
        (
            "tests/qml/tst_ink.qml".to_string(),
            Came::Red(said.to_string()),
        ),
        ("tests/qml/tst_tagcard.qml".to_string(), Came::Green),
    ];
    let why = together_verdict(said, &files);
    assert!(why.contains("did not pass together"), "{why}");
    assert!(
        why.contains(&format!(
            "tests/qml/tst_hashplate.qml finished green, then tests/qml/tst_ink.qml was the \
             first to fail: {said}"
        )),
        "the first broken boundary is named: {why}"
    );
    assert!(why.contains("not why"), "{why}");
    assert!(why.ends_with(&format!("The run said: {said}")), "{why}");
    let short = vec![
        ("a".to_string(), Came::Green),
        ("b".to_string(), Came::Unmentioned),
    ];
    assert!(
        together_verdict("killed", &short)
            .contains("a finished green, and the log names nothing from b on")
    );
    // A loop said on stderr while a file was built breaks no case.
    let green = vec![
        ("a".to_string(), Came::Green),
        ("b".to_string(), Came::Green),
    ];
    let why = together_verdict("  loop: X.qml: QML Item: Binding loop", &green);
    assert!(
        why.contains("every file finished green in the log") && !why.contains("names no file"),
        "{why}"
    );
}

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
    assert!(why.starts_with("qmltestrunner wrote no log"), "{why}");
    assert!(
        why.contains("its last 20 of 25 lines")
            && why.contains("line 24")
            && !why.contains("line 4\n"),
        "{why}"
    );
    let quiet = judged(
        "t.qml",
        &Whose::One("t.qml".to_string()),
        exit_status(1),
        String::new(),
        &[],
        "l.txt",
        "e.txt",
    )
    .expect_err("a runner that failed");
    assert!(!quiet.contains("stderr"), "{quiet}");
}

/// The boundary is where the log stops being green, whatever comes
/// after; a first file that broke has no green before it.
#[test]
fn the_first_break_is_the_first_file_not_green_and_the_one_before_it() {
    let red = Came::Red("FAIL!  : x".to_string());
    let files = vec![
        ("a".to_string(), Came::Green),
        ("b".to_string(), Came::Green),
        ("c".to_string(), red.clone()),
        ("d".to_string(), Came::Green),
    ];
    assert_eq!(first_break(&files), Some((Some("b"), "c", &red)));
    let first = vec![("a".to_string(), red.clone())];
    assert_eq!(first_break(&first), Some((None, "a", &red)));
    let short = vec![
        ("a".to_string(), Came::Green),
        ("b".to_string(), Came::Unmentioned),
    ];
    assert_eq!(
        first_break(&short),
        Some((Some("a"), "b", &Came::Unmentioned))
    );
    assert_eq!(first_break(&files[..2]), None);
}

#[test]
fn every_file_runs_once_and_all_failures_remain_red() {
    let tests: Vec<String> = ["a", "b", "c"].map(String::from).into();
    let visited = Mutex::new(Vec::new());
    let why = run_each(&tests, 1, |test| {
        visited.lock().unwrap().push(test.to_string());
        if test == "b" {
            Ok(())
        } else {
            Err(format!("failure of {test}"))
        }
    })
    .unwrap_err();
    assert_eq!(visited.into_inner().unwrap(), tests);
    assert!(why.contains("a: failure of a"), "{why}");
    assert!(why.contains("c: failure of c"), "{why}");
    assert!(run_each(&tests, 1, |_| Ok(())).is_ok());
}

/// Side by side, a file is still handed to one runner only, as many stand
/// at once as were asked for, and the red reads in the files' order however
/// the runners ended.
#[test]
fn files_side_by_side_run_once_each_and_fail_in_their_own_order() {
    let tests: Vec<String> = (0..12).map(|at| format!("f{at:02}")).collect();
    let visited = Mutex::new(Vec::new());
    let (standing, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let why = run_each(&tests, 3, |test| {
        most.fetch_max(
            standing.fetch_add(1, Ordering::SeqCst) + 1,
            Ordering::SeqCst,
        );
        if matches!(test, "f00" | "f01" | "f02") {
            // The first wave leaves once three have stood at once: a pool
            // narrower than asked never gets there, and the wait says so.
            crate::wait::until(
                "three runners to stand at once",
                || most.load(Ordering::SeqCst),
                |most| *most >= 3,
            );
        }
        visited.lock().unwrap().push(test.to_string());
        standing.fetch_sub(1, Ordering::SeqCst);
        Err(format!("failure of {test}"))
    })
    .unwrap_err();
    let mut seen = visited.into_inner().unwrap();
    seen.sort();
    assert_eq!(seen, tests, "each file once");
    assert_eq!(
        most.load(Ordering::SeqCst),
        3,
        "the width asked for, no wider"
    );
    let order: Vec<usize> = tests
        .iter()
        .map(|test| {
            why.find(&format!("{test}: failure of {test}"))
                .expect("its failure")
        })
        .collect();
    assert!(order.is_sorted(), "the failures in the files' order: {why}");
    // No more runners than files, and none for no files.
    assert!(run_each(&tests[..1], 8, |_| Ok(())).is_ok());
    assert!(run_each(&[], 8, |_| Err("nothing to run".to_string())).is_ok());
}

/// Runners that ended in any order are listed as the files are; the one
/// runner over the whole directory, which is no listed file, comes first.
#[test]
fn a_manifests_runners_are_listed_in_the_files_order() {
    let tests: Vec<String> = ["a", "b", "c"].map(String::from).into();
    let ran = |input: &str| Ran {
        input: input.to_string(),
        log: format!("{input}.txt"),
        ended: String::new(),
    };
    let runs = [ran("c"), ran("a"), ran(TESTS), ran("b")];
    let listed: Vec<&str> = in_the_files_order(&tests, &runs)
        .into_iter()
        .map(|ran| ran.input.as_str())
        .collect();
    assert_eq!(listed, [TESTS, "a", "b", "c"]);
}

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
/// (`thrown`) is not.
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

/// A throw allowed for one test stands where that test said it and is a
/// red where another did (`thrown::ALLOWED`), in a file's own process: on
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
    let why = judged(
        "tst_other.qml",
        &Whose::One("tst_other.qml".to_string()),
        status,
        logged,
        &[],
        "l.txt",
        "l.stderr.txt",
    )
    .expect_err("another test's throw in its log");
    assert!(why.contains("threw: DiffLineCell.qml"), "{why}");
    let other = Whose::One("tst_other.qml".to_string());
    let why = judged(
        "tst_other.qml",
        &other,
        status,
        green.to_string(),
        &[throw],
        "l.txt",
        "l.stderr.txt",
    )
    .expect_err("another test's throw");
    assert!(why.contains("threw: DiffLineCell.qml"), "{why}");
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
    let why = judged(
        TESTS,
        &together,
        status,
        built("NavFacts"),
        &[],
        "l.txt",
        "e.txt",
    )
    .expect_err("built for another file");
    assert!(why.contains("threw: GraphRowDelegate.qml"), "{why}");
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
    assert!(why.contains("in tst_navfacts.qml"), "{why}");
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
    assert!(
        why.contains("loop: NavSections.qml: QML NavList: Binding loop detected")
            && why.contains("stderr: l.stderr.txt"),
        "{why}"
    );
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
    // A log that fails says the failure, not the loop.
    let failed = format!("{log}FAIL!  : qmltestrunner::NavFacts::test_x() no\n");
    let why = judged(
        "t.qml",
        &Whose::One("t.qml".to_string()),
        status,
        failed,
        &[],
        "l.txt",
        "l.stderr.txt",
    )
    .expect_err("a FAIL!");
    assert!(why.starts_with("qmltestrunner exited"), "{why}");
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
    assert!(
        why.contains("no part for: pull") && why.contains("stderr: l.stderr.txt"),
        "{why}"
    );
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

/// [`outcomes`] tells files apart by their cases' names.
#[test]
fn no_two_files_declare_one_case() {
    let root = crate::tree::workspace_root();
    let mut seen = std::collections::HashMap::new();
    for test in tests_in(&root).expect("the tst_*.qml files") {
        for case in case_names(&root.join(&test)) {
            if let Some(other) = seen.insert(case.clone(), test.clone()) {
                panic!("{case} is declared by {other} and by {test}");
            }
        }
    }
}

#[test]
fn the_paths_a_compile_error_lists_are_read_back() {
    let log = "QWARN  : qmltestrunner::tst_x::compile() \n\
               \x20 Working directory: C:\\w\n\
               \x20 View: QQuickView, Import paths:\n\
               \x20   'C:\\w\\target\\qmltest\\1\\import'\n\
               \x20   'qrc:\\qt-project.org\\imports'\n\
               \x20 Plugin paths:\n\
               \x20   'C:\\Qt\\plugins'\n\
               \x20   '.'\n\
               \n\
               FAIL!  : qmltestrunner::tst_x::compile() no\n\
               \x20 Import paths:\n\
               \x20   'a later list'\n";
    let (imports, plugins) = reported_paths(log).expect("a list");
    assert_eq!(
        imports,
        [
            "C:\\w\\target\\qmltest\\1\\import",
            "qrc:\\qt-project.org\\imports"
        ]
    );
    assert_eq!(plugins, ["C:\\Qt\\plugins", "."]);
    assert_eq!(reported_paths("PASS   : qmltestrunner::A::b()\n"), None);
}

/// What the command sets wins over what it inherits; of the rest, only
/// what a Qt reads is listed.
#[test]
fn the_environment_listed_is_what_the_runner_was_given() {
    let inherited = vec![
        ("PATH".to_string(), "/usr/bin".to_string()),
        ("QT_QPA_FONTDIR".to_string(), "/elsewhere".to_string()),
        ("QT_QPA_PLATFORM".to_string(), "windows".to_string()),
        ("QML_IMPORT_TRACE".to_string(), "1".to_string()),
        ("HOME".to_string(), "/home/someone".to_string()),
    ];
    let set = vec![
        ("PATH".to_string(), Some("/qt/bin:/usr/bin".to_string())),
        ("QT_QPA_FONTDIR".to_string(), Some("/fonts".to_string())),
        ("QT_SCALE_FACTOR".to_string(), None),
    ];
    assert_eq!(
        environment(inherited, set),
        vec![
            "PATH=/qt/bin:/usr/bin  (set here)".to_string(),
            "QML_IMPORT_TRACE=1  (inherited)".to_string(),
            "QT_QPA_FONTDIR=/fonts  (set here)".to_string(),
            "QT_QPA_PLATFORM=windows  (inherited)".to_string(),
            "QT_SCALE_FACTOR  (taken away here)".to_string(),
        ]
    );
}

#[test]
fn a_manifest_says_what_ran_with_what_and_how_it_ended() {
    let m = Manifest {
        run: "1793102832-28260".to_string(),
        runner: "C:\\Qt\\6.12.0\\msvc2022_64\\bin\\qmltestrunner.exe".to_string(),
        qt: "Qt 6.12.0 at C:/Qt/6.12.0/msvc2022_64".to_string(),
        config: Some("Config: Using QtTest library 6.12.0, Qt 6.12.0".to_string()),
        import: "C:\\w\\target\\qmltest\\28260\\import".to_string(),
        reported: Some((vec!["qrc:\\qt\\qml".to_string()], vec![".".to_string()])),
        env: vec!["QT_QPA_FONTDIR=C:\\Windows\\Fonts  (set here)".to_string()],
        files: vec![
            ("tst_a.qml".to_string(), Came::Green),
            ("tst_b.qml".to_string(), Came::Red("FAIL!  : b".to_string())),
            ("tst_c.qml".to_string(), Came::NotRun),
        ],
        runs: vec!["crates/x/tests/qml -> all.txt: exit code: 67".to_string()],
    };
    let said = manifest(&m);
    for part in [
        "qmltest run 1793102832-28260",
        "runner     C:\\Qt\\6.12.0\\msvc2022_64\\bin\\qmltestrunner.exe",
        "qt         Qt 6.12.0 at C:/Qt/6.12.0/msvc2022_64",
        "qt (log)   Config: Using QtTest library 6.12.0",
        "-import    C:\\w\\target\\qmltest\\28260\\import",
        "  import  qrc:\\qt\\qml\n  plugin  .\n",
        "  QT_QPA_FONTDIR=C:\\Windows\\Fonts  (set here)\n",
        "  tst_a.qml  green\n  tst_b.qml  red    FAIL!  : b\n  tst_c.qml  not run\n",
        "  crates/x/tests/qml -> all.txt: exit code: 67\n",
    ] {
        assert!(said.contains(part), "{part:?} is not in:\n{said}");
    }
    let bare = manifest(&Manifest {
        config: None,
        reported: None,
        ..m
    });
    assert!(bare.contains("no log has a Config: line"), "{bare}");
    assert!(bare.contains("paths the runner reported: none"), "{bare}");
}

/// The newest runs stand, by the second their names start with.
#[test]
fn only_the_newest_kept_runs_stand() {
    let names: Vec<String> = [
        "1793102900-4",
        "1793102800-1",
        "1793102850-3",
        "1793102820-2",
    ]
    .map(str::to_string)
    .to_vec();
    assert_eq!(
        beyond_the_newest(names.clone(), 2),
        ["1793102800-1", "1793102820-2"]
    );
    assert!(beyond_the_newest(names, 4).is_empty());
}

/// A staging directory goes once it is old; the kept runs' directory,
/// a fresh run's, and one whose age cannot be read stay.
#[test]
fn only_old_staging_directories_are_litter() {
    let old = Some(LITTER_AGE + Duration::from_secs(1));
    let fresh = Some(Duration::from_secs(60));
    let entries = vec![
        ("28260".to_string(), old),
        ("31337".to_string(), fresh),
        ("4242".to_string(), None),
        ("failed".to_string(), old),
    ];
    assert_eq!(litter(&entries, LITTER_AGE), ["28260"]);
}

/// The count is the claim: a block this reader missed would be a case
/// nothing is owed for, and the guard would pass a run that never
/// reached it.
#[test]
fn every_test_case_in_the_tree_is_one_this_can_name() {
    let root = crate::tree::workspace_root();
    let tests = tests_in(&root).expect("the tst_*.qml files");
    assert!(tests.len() > 20, "found {} of them", tests.len());
    let mut several = 0;
    for test in &tests {
        let text = std::fs::read_to_string(root.join(test)).expect("the file");
        let blocks = text
            .lines()
            .filter(|line| line.trim().starts_with("TestCase {"))
            .count();
        let names = case_names(&root.join(test));
        assert_eq!(
            names.len(),
            blocks,
            "{test} declares {blocks} case(s) and this reader found {names:?}"
        );
        assert!(!names.is_empty(), "{test} declares none at all");
        if blocks > 1 {
            several += 1;
        }
    }
    assert!(
        several > 0,
        "a file with several cases is what the whole-file rule is for"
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

/// The files carry plenty of `name:` outside `TestCase` blocks (a
/// row's own `name` role among them).
#[test]
fn a_name_that_is_not_a_test_cases_is_not_read_as_one() {
    let root = crate::tree::workspace_root();
    let names = case_names(&root.join(Path::new(TESTS)).join("tst_navrowlight.qml"));
    assert_eq!(names, ["NavRowLight"]);
}

/// The product's modules of singletons stand in directories under `ui/`,
/// and the import path finds each where its URI says: the staging keeps
/// them as they stand, and takes nothing a module does not read.
#[test]
fn the_staging_keeps_the_modules_under_the_product_s_as_they_stand() {
    let root = Yard::new("qmltest-modules");
    let ui = root.join("ui");
    std::fs::create_dir_all(ui.join("words")).expect("the fixture's dirs");
    for (path, text) in [
        ("qmldir", "module platitude.ui\n"),
        ("Part.qml", "Item {}\n"),
        ("notes.md", "not QML\n"),
        ("words/qmldir", "module platitude.ui.words\n"),
        ("words/Words.qml", "QtObject {}\n"),
    ] {
        std::fs::write(ui.join(path), text).expect("the fixture");
    }
    let staged = root.join("import/platitude/ui");
    copy_module(&ui, &staged).expect("stage the module");
    for path in ["qmldir", "Part.qml", "words/qmldir", "words/Words.qml"] {
        assert!(staged.join(path).is_file(), "{path}");
    }
    assert!(!staged.join("notes.md").exists());
}
