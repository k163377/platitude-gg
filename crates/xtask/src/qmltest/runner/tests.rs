use super::judged;

/// A runner that dies while its file is built leaves its reason on
/// stderr alone, and its red carries the last of it.
#[test]
fn a_red_runner_says_the_last_of_its_stderr() {
    let err: Vec<String> = (0..25).map(|n| format!("line {n}")).collect();
    let why = judged(exit_status(1), String::new(), &err, "l.txt", "e.txt")
        .expect_err("a runner that failed");
    assert!(
        why.contains("line 24") && !why.contains("line 4\n"),
        "{why}"
    );
}

/// A green log is a red for a fault a line alone shows (`verify::nets`, a
/// loop here), in it or on the stderr beside it: what is said while the
/// file's items are built comes before QtTest's log begins.
#[test]
fn a_fault_in_the_log_or_on_stderr_turns_a_green_runner_red() {
    let status = exit_status(0);
    let log = "PASS   : qmltestrunner::NavFacts::cleanupTestCase()\nTotals: 1 passed\n";
    let looped = "file:///w/import/platitude/ui/NavSections.qml:162:5: QML NavList: Binding loop \
                  detected for property \"topMargin\":"
        .to_string();
    let quiet = judged(status, log.to_string(), &[], "l.txt", "l.stderr.txt");
    assert_eq!(quiet, Ok(log.to_string()));
    let why = judged(
        status,
        log.to_string(),
        &[
            "This plugin does not support propagateSizeHints()".to_string(),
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
    assert!(judged(status, logged, &[], "l.txt", "l.stderr.txt").is_err());
    // A log that fails is red whatever its runner exited with.
    let failed = format!("{log}FAIL!  : qmltestrunner::NavFacts::test_x() no\n");
    judged(status, failed, &[], "l.txt", "l.stderr.txt").expect_err("a FAIL!");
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
