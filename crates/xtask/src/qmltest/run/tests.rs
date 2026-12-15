use super::{
    Came, Setup, TESTS, TOGETHER_LOG, all_together, first_break, log_of, run_each, run_one,
    together_verdict,
};
use crate::yard::Yard;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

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

/// A failed `compare` says its two values in Latin-1 on every OS
/// (`QuickTestResult::compare`, v6.12.1): the red of the file's own process
/// and of the one process say the failure past the letter no UTF-8 spells.
#[test]
fn a_failure_is_said_though_its_log_is_not_utf8() {
    let stood = Stood::new(
        "qmltest-compared",
        b"PASS   : qmltestrunner::Probe::initTestCase()\n\
          FAIL!  : qmltestrunner::Probe::test_name() the name\n\
          \x20  Actual   (): cafe\n\
          \x20  Expected (): caf\xe9\n\
          PASS   : qmltestrunner::Probe::cleanupTestCase()\n\
          Totals: 2 passed, 1 failed\n",
        1,
    );
    let failed = "FAIL!  : qmltestrunner::Probe::test_name() the name";
    let why = stood.alone().expect_err("a failed compare");
    assert!(
        why.starts_with("qmltestrunner exited")
            && why.contains(failed)
            && why.contains("Expected (): caf\u{fffd}"),
        "{why}"
    );
    let why = stood.together().expect_err("a failed compare");
    assert!(
        why.contains(&format!("tst_probe.qml, the first file, failed: {failed}")),
        "{why}"
    );
}

/// What Qt logs is in the machine's 8-bit code page (`qPrintable`), CP932
/// here: a file that passed is green past it, its finished cases read.
#[test]
fn a_passed_file_is_green_though_its_log_is_not_utf8() {
    let stood = Stood::new(
        "qmltest-warned",
        b"PASS   : qmltestrunner::Probe::initTestCase()\n\
          QWARN  : qmltestrunner::Probe::test_name() qml: \x93\xfa\x96\x7b\x8c\xea\n\
          PASS   : qmltestrunner::Probe::cleanupTestCase()\n\
          Totals: 3 passed, 0 failed\n",
        0,
    );
    assert_eq!(stood.alone(), Ok(()));
    assert_eq!(stood.together(), Ok(()));
}

/// A tree with one QtTest file in it, and what a program standing in for
/// `qmltestrunner` leaves as its log (`said.txt`) and exits with.
struct Stood {
    root: Yard,
    test: String,
    code: u8,
}

impl Stood {
    const WORK: &str = "target/qmltest/4242";

    fn new(name: &str, said: &[u8], code: u8) -> Stood {
        let root = Yard::new(name);
        let test = format!("{TESTS}/tst_probe.qml");
        for dir in [TESTS, Self::WORK] {
            std::fs::create_dir_all(root.join(dir)).expect("the tree");
        }
        std::fs::write(root.join(&test), "TestCase {\n    name: \"Probe\"\n}\n")
            .expect("the test file");
        std::fs::write(root.join("said.txt"), said).expect("what the runner says");
        Stood { root, test, code }
    }

    /// The file in a process of its own.
    fn alone(&self) -> Result<(), String> {
        self.over(&log_of(&self.test), |setup| {
            run_one(setup, &self.test, &Mutex::default())
        })
    }

    /// Every file in one process.
    fn together(&self) -> Result<(), String> {
        self.over(TOGETHER_LOG, |setup| {
            all_together(setup, std::slice::from_ref(&self.test), &Mutex::default())
        })
    }

    /// `run`, its runner leaving `log` in the staging directory.
    fn over(
        &self,
        log: &str,
        run: impl FnOnce(&Setup) -> Result<(), String>,
    ) -> Result<(), String> {
        run(&Setup {
            root: &self.root,
            work: Self::WORK,
            import: &self.root.join("import"),
            path: &std::env::var_os("PATH").unwrap_or_default(),
            runner: &stand_in(&self.root, &format!("{}/{log}", Self::WORK), self.code),
        })
    }
}

/// A program that copies `said.txt` to `at`, both under `root`, which it
/// runs in, and exits `code`.
#[cfg(windows)]
fn stand_in(root: &Path, at: &str, code: u8) -> PathBuf {
    let program = root.join("runner.cmd");
    let at = at.replace('/', "\\");
    std::fs::write(
        &program,
        format!("@copy /b /y said.txt {at} >nul\r\n@exit /b {code}\r\n"),
    )
    .expect("the stand-in");
    program
}

/// Written by a shell of its own: a file this process wrote may still be
/// open in a child another test is starting, and no one can run a file open
/// for writing (`ETXTBSY`).
#[cfg(unix)]
fn stand_in(root: &Path, at: &str, code: u8) -> PathBuf {
    let wrote = std::process::Command::new("sh")
        .args(["-c", "printf %s \"$1\" > runner.sh && chmod +x runner.sh"])
        .arg("sh")
        .arg(format!("#!/bin/sh\ncp said.txt {at}\nexit {code}\n"))
        .current_dir(root)
        .status()
        .expect("sh");
    assert!(wrote.success(), "{wrote}");
    root.join("runner.sh")
}
