use super::{TESTS, case_names, tests_in};
use std::path::Path;

/// [`super::super::log::outcomes`] tells files apart by their cases' names.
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

/// The files carry plenty of `name:` outside `TestCase` blocks (a
/// row's own `name` role among them).
#[test]
fn a_name_that_is_not_a_test_cases_is_not_read_as_one() {
    let root = crate::tree::workspace_root();
    let names = case_names(&root.join(Path::new(TESTS)).join("tst_navrowlight.qml"));
    assert_eq!(names, ["NavRowLight"]);
}
