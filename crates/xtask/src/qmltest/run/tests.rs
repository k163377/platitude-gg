use super::{Came, first_break, run_each, together_verdict};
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
