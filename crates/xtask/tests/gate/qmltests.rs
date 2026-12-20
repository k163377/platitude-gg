//! What the QML tests are owed by, and what keeps their stamp: a change at
//! any boundary a run of them reads across — the runner as built, Qt's
//! selection and its pin, what it stages and hands `qmltestrunner`, what
//! the tests load past that, and on the Linux side the image and what
//! starts the run in it — plans both steps that read it, moves their key
//! and runs them; a change to nothing a run reads leaves their green.

use std::collections::BTreeMap;

use crate::support::{Ran, Sandbox};

const HOST: &str = "qmltest";
const LINUX: &str = "qmltest-linux";
const BOTH: &[&str] = &[HOST, LINUX];
const TEST: &str = "crates/platitude-app/tests/qml/tst_census.qml";
const QT: &str = "crates/xtask/src/qt.rs";

/// The miniature's QML test run: the runner, which stages the product's
/// module and hands the tests' directory over (named in its strings, as
/// the real one names them) and finds Qt through `qt.rs`, whose own tests
/// read the seat module; a test that loads the harness's module and a
/// helper by relative import; a stub; and the module that starts a run in
/// the container.
fn with_the_qml_runner(name: &str) -> (Sandbox, String) {
    let sb = Sandbox::new(name);
    let files: &[(&str, &str)] = &[
        (
            "crates/xtask/src/main.rs",
            "mod demo;\nmod entry;\nmod startup;\nmod linux;\nmod qmltest;\nmod qt;\nmod seats;\nmod verify;\nfn main() {}\n",
        ),
        (
            "crates/xtask/src/qmltest/mod.rs",
            "use crate::qt;\nconst TESTS: &str = \"crates/platitude-app/tests/qml\";\n\
             const UI: &str = \"crates/platitude-app/src/ui\";\n\
             pub fn run() { let _ = (TESTS, UI); }\n",
        ),
        (
            "crates/xtask/src/entry.rs",
            "pub fn run() { crate::startup::prepare(); }\n",
        ),
        ("crates/xtask/src/startup.rs", "pub fn prepare() {}\n"),
        (QT, &qt("C:\\\\Windows\\\\Fonts", "")),
        ("crates/xtask/src/seats.rs", "pub fn seat() {}\n"),
        (
            "crates/xtask/src/linux/mod.rs",
            "mod container;\nmod run;\npub use run::run;\n",
        ),
        (
            "crates/xtask/src/linux/run.rs",
            "use super::container;\npub fn run() { container::exec_in(); }\n",
        ),
        (
            "crates/xtask/src/linux/container.rs",
            "pub fn exec_in() { let _ = \"PGGDEV_IN_CONTAINER=1\"; }\n",
        ),
        (TEST, &census("")),
        (
            "crates/platitude-app/tests/qml/painted.js",
            ".pragma library\nfunction ink() { return 1 }\n",
        ),
        (
            "crates/platitude-app/tests/qml/stubs/GitFacts.qml",
            "pragma Singleton\nQtObject {}\n",
        ),
    ];
    for (path, text) in files {
        sb.write(&sb.seat, path, text);
    }
    let base = sb.commit_all(&sb.seat, "test: the QML runner", &[]);
    // Stamped once, so every later key is weighed against a green.
    sb.gate_ok(&sb.seat, &[]);
    let _ = sb.ran();
    (sb, base)
}

/// Qt's selection: the variable the offscreen fonts are found by, the
/// pin, and a test of its own that reads the seat module; `note` a
/// comment over it.
fn qt(fonts: &str, note: &str) -> String {
    format!(
        "{note}pub const PIN: &str = \".qt-version\";\npub fn path_with_qt() {{}}\n\
         pub fn offscreen_fonts() -> (&'static str, &'static str) {{ (\"QT_QPA_FONTDIR\", \"{fonts}\") }}\n\
         #[cfg(test)]\nmod tests {{\n    #[test]\n    fn t() {{ crate::seats::seat(); }}\n}}\n"
    )
}

/// The test file, `body` inside its case.
fn census(body: &str) -> String {
    format!(
        "import QtTest\nimport platitude.ui\nimport \"../../src/auto\" as Automation\n\
         import \"painted.js\" as Painted\nItem {{\n    Automation.Driver {{}}\n    \
         TestCase {{\n        name: \"Census\"\n{body}    }}\n}}\n"
    )
}

/// Each planned step's key, by id, off a dry run against main: on this
/// branch the QML tests are always planned.
fn keys(sb: &Sandbox) -> BTreeMap<String, String> {
    sb.gate_ok(&sb.seat, &["--dry-run"])
        .lines()
        .filter_map(|line| {
            let (row, key) = line.split_once("  key ")?;
            let (_, id) = row.split_once("] ")?;
            Some((id.to_string(), key.trim().to_string()))
        })
        .collect()
}

/// One change at each boundary, in turn: the file, its new text, the
/// steps that read it, and what it is to a run.
type Boundary = (&'static str, String, &'static [&'static str], &'static str);

/// What the runner stages and hands `qmltestrunner`.
fn handed() -> Vec<Boundary> {
    vec![
        (
            TEST,
            census("        function test_it() { compare(Painted.ink(), 1) }\n"),
            BOTH,
            "a test's body, which the runner hands over and reads for its cases",
        ),
        (
            "crates/platitude-app/src/ui/StashPane.qml",
            "Item {\n    property var model: StashModel\n    property int rows: 1\n}\n".into(),
            BOTH,
            "the product's QML, staged as the module the tests import",
        ),
        (
            "crates/platitude-app/src/auto/Driver.qml",
            "Item {\n    width: 1\n}\n".into(),
            BOTH,
            "the harness's QML, which a test loads by relative import",
        ),
        (
            "crates/platitude-app/tests/qml/stubs/GitFacts.qml",
            "pragma Singleton\nQtObject {\n    property bool ready: true\n}\n".into(),
            BOTH,
            "a stub, staged in place of the app's own module",
        ),
        (
            "crates/platitude-app/tests/qml/painted.js",
            ".pragma library\nfunction ink() { return 2 }\n".into(),
            BOTH,
            "a JS helper the tests import",
        ),
    ]
}

/// The runner as built, and what it runs under.
fn built_and_run_under() -> Vec<Boundary> {
    vec![
        (
            "crates/xtask/src/qmltest/mod.rs",
            "use crate::qt;\nconst TESTS: &str = \"crates/platitude-app/tests/qml\";\n\
             const UI: &str = \"crates/platitude-app/src/ui\";\n\
             pub fn run() { let _ = (TESTS, UI, \"-platform\"); }\n"
                .into(),
            BOTH,
            "the runner's own code",
        ),
        (
            "crates/xtask/src/main.rs",
            "mod demo;\nmod entry;\nmod startup;\nmod linux;\nmod qmltest;\nmod qt;\nmod seats;\nmod verify;\n\
             fn main() { qmltest::run(); }\n"
                .into(),
            BOTH,
            "the binary's entry, which hands the run to the runner",
        ),
        (
            QT,
            qt("C:\\\\Fonts", ""),
            BOTH,
            "Qt's selection and the fonts' variable, one file both sides compile",
        ),
        (
            ".qt-version",
            "6.11.0\n".into(),
            BOTH,
            "the Qt pin the host's selection holds the Qt to and the image is built at",
        ),
        (
            ".cargo/config.toml",
            "[env]\nCFLAGS = \"-DPROBE\"\n".into(),
            BOTH,
            "cargo's [env], which the runner's run inherits",
        ),
    ]
}

/// The image, and what starts the run in it: the Linux side's alone.
fn of_the_container() -> Vec<Boundary> {
    vec![
        (
            "ci/linux/Dockerfile",
            "FROM ubuntu\nENV LANG=ja_JP.UTF-8\n".into(),
            &[LINUX],
            "the image's environment, the container's alone",
        ),
        (
            "crates/xtask/src/linux/container.rs",
            "pub fn exec_in() { let _ = \"PGGDEV_IN_CONTAINER=2\"; }\n".into(),
            &[LINUX],
            "what starts the run in the container and hands it its environment",
        ),
    ]
}

/// One change at each of `boundaries` in turn, on a sandbox of their own:
/// the steps that read the file are planned unstamped with a moved key and
/// run, the others keep their key and their green. The keys before a
/// change are the ones read after the change before it.
fn each_owes_what_reads_it(name: &str, boundaries: Vec<Boundary>) {
    let (sb, mut base) = with_the_qml_runner(name);
    let mut before = keys(&sb);
    for (file, text, owed, why) in boundaries {
        sb.write(&sb.seat, file, &text);
        let head = sb.commit_all(&sb.seat, &format!("feat: {file}"), &[]);
        let plan = sb.gate_ok(&sb.seat, &["--main", &base, "--dry-run"]);
        let after = keys(&sb);
        for id in BOTH {
            let row = format!("] {id}  key ");
            if owed.contains(id) {
                let planned = plan
                    .lines()
                    .any(|line| line.contains(&row) && line.trim_start().starts_with("run "));
                assert!(planned, "{why}: {id} is owed and unstamped\n{plan}");
                assert_ne!(before.get(*id), after.get(*id), "{why}: {id}'s key");
            } else {
                assert!(!plan.contains(&row), "{why}: {id} reads none of it\n{plan}");
                assert_eq!(before.get(*id), after.get(*id), "{why}: {id}'s key");
            }
        }
        sb.gate_ok(&sb.seat, &["--main", &base]);
        let ran = sb.ran();
        for id in BOTH {
            assert_eq!(
                ran.contains(*id),
                owed.contains(id),
                "{why}: {id}; ran {ran:?}"
            );
        }
        base = head;
        before = after;
    }
}

#[test]
fn a_change_to_what_a_qml_test_run_is_handed_owes_it_and_runs_it() {
    each_owes_what_reads_it("qmltest-handed", handed());
}

#[test]
fn a_change_to_the_qml_runner_or_what_it_runs_under_owes_the_run_and_runs_it() {
    each_owes_what_reads_it("qmltest-runner", built_and_run_under());
}

#[test]
fn a_change_to_the_container_owes_the_linux_qml_tests_alone() {
    each_owes_what_reads_it("qmltest-container", of_the_container());
}

/// A helper a test imports by a single-quoted path spelled across lines
/// with a comment in it — an import Qt takes as it takes the double-quoted
/// one-line spelling — and what that helper imports in turn are what a
/// run reads: a change to either plans both steps, moves their keys and
/// runs them, and the run after, with nothing changed, is the stamps'.
#[test]
fn a_helper_imported_in_any_spelling_owes_the_qml_tests_until_they_run_again() {
    let (sb, _) = with_the_qml_runner("qmltest-import");
    let helper = "crates/platitude-app/shared/helper.js";
    let inner = "crates/platitude-app/shared/inner.js";
    let test = census("        function test_it() { compare(Extra.answer(), 42) }\n").replace(
        "import QtTest\n",
        "import QtTest\nimport\n    '../../shared/helper.js' /* the shared answer */\n    as Extra\n",
    );
    sb.write(&sb.seat, TEST, &test);
    sb.write(
        &sb.seat,
        helper,
        ".import 'inner.js' as Inner\nfunction answer() { return Inner.base() + 41 }\n",
    );
    sb.write(&sb.seat, inner, "function base() { return 1 }\n");
    sb.commit_all(&sb.seat, "test: a shared helper", &[]);
    sb.gate_ok(&sb.seat, &[]);
    sb.ran().holds(BOTH);
    for (file, text) in [
        (
            helper,
            ".import 'inner.js' as Inner\nfunction answer() { return Inner.base() + 42 }\n",
        ),
        (inner, "function base() { return 0 }\n"),
    ] {
        let before = keys(&sb);
        let base = sb.head(&sb.seat);
        sb.write(&sb.seat, file, text);
        sb.commit_all(&sb.seat, &format!("test: {file} answers otherwise"), &[]);
        let after = keys(&sb);
        for id in BOTH {
            assert_ne!(before.get(*id), after.get(*id), "{file}: {id}");
        }
        let plan = sb.gate_ok(&sb.seat, &["--main", &base, "--dry-run"]);
        assert!(
            plan.contains("] qmltest  key ") && plan.contains("] qmltest-linux  key "),
            "{file}\n{plan}"
        );
        sb.gate_ok(&sb.seat, &[]);
        sb.ran().holds(BOTH);
        sb.gate_ok(&sb.seat, &[]);
        sb.ran().lacks(BOTH);
    }
}

/// What no run reads plans no QML test by itself, and leaves the green
/// the branch's own reach still asks for: a file only the runner's tests
/// read, the product's Rust (a stub stands in for the app's module), and
/// the tests' prose. A comment in the runner's Rust is planned and keeps
/// the stamp; a comment in a test is part of the text the runner reads
/// for its cases, and runs both again.
#[test]
fn what_a_qml_test_run_does_not_read_keeps_its_green() {
    let (sb, _) = with_the_qml_runner("qmltest-unread");
    let unread: [(&str, String, &str); 4] = [
        (
            "crates/xtask/src/seats.rs",
            "pub fn seat() { let _ = 1; }\n".into(),
            "read by the runner's tests alone",
        ),
        (
            "crates/platitude-core/src/refs.rs",
            "pub fn refs() { let _ = 3; }\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n"
                .into(),
            "the product's Rust",
        ),
        (
            "crates/platitude-app/tests/qml/README.md",
            "# How they are run\n".into(),
            "the tests' prose",
        ),
        (
            QT,
            qt("C:\\\\Windows\\\\Fonts", "/// Where Qt is found.\n"),
            "a comment in the runner's Rust",
        ),
    ];
    for (file, text, why) in unread {
        let base = sb.head(&sb.seat);
        sb.write(&sb.seat, file, &text);
        sb.commit_all(&sb.seat, &format!("chore: {file}"), &[]);
        let plan = sb.gate_ok(&sb.seat, &["--main", &base, "--dry-run"]);
        let planned = plan.contains("] qmltest  key ");
        assert_eq!(planned, file == QT, "{why}\n{plan}");
        // The branch's reach owes both; the stamps answer for them.
        sb.gate_ok(&sb.seat, &[]);
        sb.ran().lacks(BOTH);
        let ledger = sb.ledger(&sb.seat);
        for id in BOTH {
            let row = ledger.iter().find(|(_, step, _)| step == id);
            assert!(
                row.is_some_and(|(_, _, outcome)| outcome == "cached"),
                "{why}: {id} {row:?}"
            );
        }
    }
    sb.write(
        &sb.seat,
        TEST,
        &census("        // The census, read from the window it takes.\n"),
    );
    sb.commit_all(&sb.seat, "docs(app-ui): the census", &[]);
    sb.gate_ok(&sb.seat, &[]);
    sb.ran().holds(BOTH);
}

#[test]
fn inherited_qt_changes_invalidate_the_host_green_and_then_cache_again() {
    let (sb, _) = with_the_qml_runner("qmltest-host-environment");
    for variable in ["QT_BIN", "QT_SCALE_FACTOR"] {
        let changed = [(variable, "2")];
        let (ok, text) = sb.gate(&sb.seat, &[], &changed);
        assert!(ok, "{text}");
        sb.ran().holds(&[HOST]);
        assert!(text.contains("[linux] cached qmltest-linux"), "{text}");
        let (ok, text) = sb.gate(&sb.seat, &[], &changed);
        assert!(ok, "{text}");
        sb.ran().lacks(BOTH);
        sb.gate_ok(&sb.seat, &[]);
        sb.ran().lacks(BOTH);
    }
}

#[test]
fn an_implicitly_imported_sibling_moves_both_keys_and_selects_both_runs() {
    let (sb, _) = with_the_qml_runner("qmltest-sibling");
    let plain = "crates/platitude-app/shared/Plain.qml";
    let neighbour = "crates/platitude-app/shared/Neighbour.qml";
    sb.write(
        &sb.seat,
        TEST,
        &census("function test_it() { Qt.createComponent('../../shared/Plain.qml') }\n"),
    );
    sb.write(&sb.seat, plain, "import QtQuick\nNeighbour {}\n");
    sb.write(
        &sb.seat,
        neighbour,
        "import QtQuick\nItem { property int answer: 41 }\n",
    );
    sb.commit_all(&sb.seat, "test: an implicit sibling", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let before = keys(&sb);
    let base = sb.head(&sb.seat);
    sb.write(
        &sb.seat,
        neighbour,
        "import QtQuick\nItem { property int answer: 42 }\n",
    );
    sb.commit_all(&sb.seat, "test: the sibling changes", &[]);
    let after = keys(&sb);
    for id in BOTH {
        assert_ne!(before.get(*id), after.get(*id), "{id}");
    }
    let plan = sb.gate_ok(&sb.seat, &["--main", &base, "--dry-run"]);
    assert!(
        plan.contains("] qmltest  key ") && plan.contains("] qmltest-linux  key "),
        "{plan}"
    );
    sb.gate_ok(&sb.seat, &[]);
    sb.ran().holds(BOTH);
    sb.gate_ok(&sb.seat, &[]);
    sb.ran().lacks(BOTH);
}

/// A component a test loads is the file Qt reads: it is owed both runs
/// when it changes, until they run again; then a run with nothing changed
/// is their stamps'. Two loads stand for the two readings a target passes
/// through — a value worked out (`plan::imports`) and a URL whose text is
/// not the file's name (`plan::urls`); how each spelling of either is read
/// is those modules' own tests'.
#[test]
fn a_component_a_test_loads_owes_the_qml_tests_until_they_run_again() {
    let (sb, _) = with_the_qml_runner("qmltest-loader");
    let card = "crates/platitude-app/shared/Card.qml";
    let spaced = "crates/platitude-app/shared/Card View.qml";
    for (n, (load, file)) in [
        ("Loader { source: \"../../shared/\" + \"Card.qml\" }", card),
        (
            "Loader { source: \"../../shared/Card%20View.qml\" }",
            spaced,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let test = census(&format!("        {load}\n"));
        sb.write(&sb.seat, TEST, &test);
        sb.write(
            &sb.seat,
            file,
            &format!("import QtQuick\nItem {{ width: {} }}\n", 42 + n),
        );
        sb.commit_all(&sb.seat, &format!("test: a card loaded by {load}"), &[]);
        sb.gate_ok(&sb.seat, &[]);
        sb.ran().holds(BOTH);
        let before = keys(&sb);
        let base = sb.head(&sb.seat);
        sb.write(
            &sb.seat,
            file,
            &format!("import QtQuick\nItem {{ width: {} }}\n", 52 + n),
        );
        sb.commit_all(&sb.seat, "test: the card widens", &[]);
        let after = keys(&sb);
        for id in BOTH {
            assert!(after.contains_key(*id), "{load}: {id} unkeyed");
            assert_ne!(before.get(*id), after.get(*id), "{load}: {id}");
        }
        let plan = sb.gate_ok(&sb.seat, &["--main", &base, "--dry-run"]);
        assert!(
            plan.contains("] qmltest  key ") && plan.contains("] qmltest-linux  key "),
            "{load}\n{plan}"
        );
        sb.gate_ok(&sb.seat, &[]);
        sb.ran().holds(BOTH);
        sb.gate_ok(&sb.seat, &[]);
        sb.ran().lacks(BOTH);
    }
}

/// A load whose target nothing here works out names no input a key could
/// answer for: both runs are owed on every gate, nothing changed or not,
/// run, and stamp nothing to be reused; the plan says why. Two loads stand
/// for the two ways a target goes unnamed — a value read off a name
/// (`plan::imports`) and a path Qt reads otherwise than as written
/// (`plan::urls`); which spellings fall under either is those modules' own
/// tests'.
#[test]
fn a_load_nothing_works_out_runs_the_qml_tests_on_every_gate() {
    let (sb, _) = with_the_qml_runner("qmltest-unworked");
    for load in [
        "property string where: \"Card\"\n        Loader { source: \"../../shared/\" + where + \".qml\" }",
        "Loader { source: \"../../shared%2FCard.qml\" }",
    ] {
        sb.write(&sb.seat, TEST, &census(&format!("        {load}\n")));
        sb.commit_all(&sb.seat, &format!("test: a card loaded by {load}"), &[]);
        sb.gate_ok(&sb.seat, &[]);
        sb.ran().holds(BOTH);
        let plan = sb.gate_ok(&sb.seat, &["--dry-run"]);
        assert!(
            plan.contains("] qmltest  unkeyed") && plan.contains("] qmltest-linux  unkeyed"),
            "{load}\n{plan}"
        );
        sb.gate_ok(&sb.seat, &[]);
        sb.ran().holds(BOTH);
        let ledger = sb.ledger(&sb.seat);
        for id in BOTH {
            assert!(
                ledger
                    .iter()
                    .any(|(_, step, outcome)| step == id && outcome == "ran"),
                "{load}: {id} reused a stamp: {ledger:?}"
            );
        }
    }
    let base = sb.head(&sb.seat);
    sb.write(
        &sb.seat,
        "crates/platitude-app/shared/Card.qml",
        "import QtQuick\nItem {}\n",
    );
    sb.commit_all(&sb.seat, "test: a card appears", &[]);
    let plan = sb.gate_ok(&sb.seat, &["--main", &base, "--dry-run"]);
    assert!(
        plan.contains("] qmltest  unkeyed") && plan.contains("] qmltest-linux  unkeyed"),
        "{plan}"
    );
    sb.gate_ok(&sb.seat, &[]);
    sb.ran().holds(BOTH);
}

#[test]
fn shared_startup_dependencies_and_nested_module_files_move_the_green() {
    let (sb, _) = with_the_qml_runner("qmltest-startup-nested");
    for (path, text) in [
        (
            "crates/xtask/src/startup.rs",
            "pub fn prepare() { let _ = 42; }\n",
        ),
        (
            "crates/platitude-app/tests/qml/nested/qmldir",
            "Card 1.0 ../../../../../shared/Card.qml\n",
        ),
        ("shared/Card.qml", "import QtQuick\nItem { width: 42 }\n"),
    ] {
        sb.write(&sb.seat, path, text);
        sb.commit_all(&sb.seat, "test: change a transitive input", &[]);
        sb.gate_ok(&sb.seat, &[]);
        let ran = sb.ran();
        for step in BOTH {
            assert!(ran.contains(*step), "{path}: {ran:?}");
        }
        sb.gate_ok(&sb.seat, &[]);
        let ran = sb.ran();
        for step in BOTH {
            assert!(!ran.contains(*step), "cached {path}: {ran:?}");
        }
    }
}
