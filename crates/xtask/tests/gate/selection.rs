//! Which steps a change owes: what the reach of its diff selects, and
//! what it leaves alone.

use std::collections::BTreeSet;

use crate::support::{ALWAYS, Ran, Sandbox, set, without_always};

#[test]
fn a_docs_only_change_owes_the_always_steps_and_nothing_else() {
    let sb = Sandbox::new("docs");
    sb.write(&sb.seat, "internal-docs/notes.md", "# notes\n\nmore\n");
    sb.commit_all(&sb.seat, "docs: more", &[]);
    let text = sb.gate_ok(&sb.seat, &["--dry-run"]);
    assert!(text.contains("no step reads these"), "{text}");
    let text = sb.gate_ok(&sb.seat, &[]);
    assert!(text.contains("gate: PASS"), "{text}");
    assert_eq!(sb.ran(), set(&ALWAYS));
}

#[test]
fn markdown_named_by_code_or_under_build_inputs_only_owes_consistency_checks() {
    let sb = Sandbox::new("markdown-inputs");
    let paths = [
        "internal-docs/P3-確認事項.md",
        "CLAUDE.md",
        ".cargo/notes.md",
        "crates/platitude-app/assets/README.md",
        "crates/xtask/src/verify/README.md",
        "crates/platitude-core/src/README.MD",
    ];
    for path in paths {
        sb.write(&sb.repo, path, "# Before\n");
    }
    sb.write(&sb.repo, "crates/xtask/src/notices.rs",
        "pub fn notice() -> &'static str { \"internal-docs/P3-確認事項.md\" }\n#[test]\nfn notice_names_the_doc() { assert!(!notice().is_empty()); }\n");
    sb.write(
        &sb.repo,
        "crates/xtask/src/main.rs",
        "mod notices;\nfn main() {}\n",
    );
    sb.commit_all(
        &sb.repo,
        "test: markdown references",
        &[("PGGDEV_GATE_SKIP", "1")],
    );
    sb.git_ok(&sb.seat, &["merge", "--ff-only", "main"]);
    for path in paths {
        sb.write(&sb.seat, path, "# After\n");
    }
    sb.commit_all(&sb.seat, "docs: edit named and nested markdown", &[]);
    sb.gate_ok(&sb.seat, &[]);
    assert_eq!(sb.ran(), set(&ALWAYS));

    sb.write_refs(&sb.seat, 2);
    sb.commit_all(&sb.seat, "feat(core): change beside markdown", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let ran = without_always(&sb.ran());
    assert!(ran.contains("test platitude-core 1"), "{ran:?}");
    assert!(
        !ran.iter().any(|id| id.starts_with("test xtask")),
        "{ran:?}"
    );
}

#[test]
fn a_core_change_owes_what_reads_it_and_nothing_beside_it() {
    let sb = Sandbox::new("core");
    sb.write(&sb.seat, "crates/platitude-core/src/stash.rs", "pub fn stash() { let _ = 1; }\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn t() { stash() }\n}\n");
    sb.commit_all(&sb.seat, "feat(core): stash", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let ran = without_always(&sb.ran());
    ran.holds(&[
        "clippy platitude-core",
        "clippy-linux platitude-core",
        "clippy platitude-app",
        "test platitude-core 1",
        "test platitude-core 1 linux",
        "test platitude-app 1",
        "test it 1",
        "test it 1 linux",
        "shipped",
        "verify stash --preset basic",
        "verify-linux stash --preset basic",
        "bare",
    ]);
    ran.lacks(&["clippy xtask", "test xtask 1"]);
}

#[test]
fn a_leaf_core_change_stays_narrow() {
    let sb = Sandbox::new("leaf");
    sb.write_refs(&sb.seat, 2);
    sb.commit_all(&sb.seat, "feat(core): refs", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let ran = without_always(&sb.ran());
    assert_eq!(
        ran,
        set(&[
            "clippy platitude-core",
            "clippy-linux platitude-core",
            "test platitude-core 1",
            "test platitude-core 1 linux",
            "test it 1",
            "test it 1 linux",
            "bare",
        ])
    );
}

#[test]
fn a_qml_change_owes_every_registered_line_and_no_rust_test() {
    let sb = Sandbox::new("qml");
    sb.write_pane(&sb.seat, 1);
    sb.commit_all(&sb.seat, "feat(app-ui): pane", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let ran = without_always(&sb.ran());
    assert_eq!(
        ran,
        set(&[
            "qmltest",
            "qmltest-linux",
            "shipped",
            "shot-check",
            "records-check",
            "verify stash --preset basic",
            "verify-linux stash --preset basic",
            "bare"
        ])
    );
}

/// The lines records-check runs are held to their rows' promises as a
/// verb's own run is: a promise moved on one of them moves its key.
#[test]
fn a_promise_moved_on_a_line_records_check_runs_moves_its_key() {
    let sb = Sandbox::new("records-promise");
    let key = |sb: &Sandbox| {
        sb.gate_ok(&sb.seat, &["--dry-run"])
            .lines()
            .find_map(|line| {
                line.split_once("] records-check  key ")
                    .map(|(_, key)| key.trim().to_string())
            })
    };
    sb.write_pane(&sb.seat, 1);
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        "*\tStashPane\nstash --preset basic\t-\npush\t-\n",
    );
    sb.commit_all(&sb.seat, "feat(app-ui): pane", &[]);
    let before = key(&sb);
    assert!(before.is_some(), "records-check is owed by the pane");
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        "*\tStashPane\nstash --preset basic\t-\npush\tMain\n",
    );
    sb.commit_all(&sb.seat, "chore: push promises the main window too", &[]);
    assert_ne!(key(&sb), before);
}

#[test]
fn a_promise_moved_on_the_shot_line_moves_its_key_and_selects_it() {
    let sb = Sandbox::new("shot-promise");
    sb.write_pane(&sb.seat, 1);
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        "*\tStashPane\nstash --preset basic\t-\ncommit-menu\t-\n",
    );
    let base = sb.commit_all(&sb.seat, "test: shot promises", &[]);
    let key = |plan: &str| {
        plan.lines().find_map(|line| {
            line.split_once("] shot-check  key ")
                .map(|(_, key)| key.trim().to_string())
        })
    };
    let before = key(&sb.gate_ok(&sb.seat, &["--dry-run"]));
    assert!(before.is_some());
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        "*\tStashPane\nstash --preset basic\t-\ncommit-menu\tMain\n",
    );
    sb.commit_all(&sb.seat, "test: changed shot promise", &[]);
    let after = key(&sb.gate_ok(&sb.seat, &["--dry-run", "--main", &base]));
    assert!(after.is_some(), "the changed contract selects its check");
    assert_ne!(before, after);
}

/// A popup stands only when a line opens it, so a change to it is shown
/// by the line that names it alone; the selection still runs every
/// registered line, and says what a selection by what the lines show
/// would have run (反映前テストの機械化.md §動詞を絞るのは段 1 だけ).
#[test]
fn a_qml_leaf_owes_every_line_and_reports_the_selection_by_what_they_show() {
    let sb = Sandbox::new("qml-shown");
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/SettingsDialog.qml",
        "Popup {\n    property int x: 1\n}\n",
    );
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/Main.qml",
        "Item {\n    spacing: Theme.gap\n    StashPane {}\n    SettingsDialog {}\n}\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        "*\tStashPane\nstash --preset basic\t-\nsettings --preset basic\tSettingsDialog\n",
    );
    let base = sb.commit_all(&sb.seat, "feat(app-ui): a dialog", &[]);
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/SettingsDialog.qml",
        "Popup {\n    property int x: 2\n}\n",
    );
    sb.commit_all(&sb.seat, "feat(app-ui): the dialog moved", &[]);
    let text = sb.gate_ok(&sb.seat, &["--main", &base, "--dry-run"]);
    assert!(
        text.contains("verbs: 2 selected, 1 of them on the container too; 0 left")
            && text.contains("by what they show: 1"),
        "{text}"
    );
    sb.gate_ok(&sb.seat, &["--main", &base]);
    let ran = without_always(&sb.ran());
    assert_eq!(
        ran,
        set(&[
            "qmltest",
            "qmltest-linux",
            "shipped",
            "shot-check",
            "records-check",
            "verify stash --preset basic",
            "verify-linux stash --preset basic",
            "verify settings --preset basic",
            "bare"
        ])
    );
}

#[test]
fn a_dialog_closed_before_the_picture_still_owes_its_escape_verb() {
    let sb = Sandbox::new("closed-dialog");
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/Main.qml",
        "Item { SettingsDialog {} }\n",
    );
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/SettingsDialog.qml",
        "Item { function escapeOut() {} }\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        "*\tStashPane\nsettings\tSettingsDialog\nsettings-escape\tSettingsDialog\n",
    );
    let base = sb.commit_all(&sb.seat, "test: dialog fixture", &[]);
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/SettingsDialog.qml",
        "Item { function escapeOut() { return false } }\n",
    );
    sb.commit_all(&sb.seat, "fix(ui): broken escape handler", &[]);
    let red = "verify settings-escape";
    let (ok, text) = sb.gate(
        &sb.seat,
        &["--main", &base],
        &[("PGGDEV_GATE_FAKE_FAIL", red)],
    );
    assert!(!ok && text.contains("nothing stamped"), "{text}");
    assert!(sb.ran().contains(red), "{text}");
}

#[test]
fn a_harness_change_without_qml_edges_owes_every_registered_line() {
    let sb = Sandbox::new("harness-no-qml");
    sb.write(
        &sb.seat,
        "crates/xtask/src/main.rs",
        "mod qmltest;\nmod seats;\nmod verify;\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/src/verify/mod.rs",
        "pub fn run() {}\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        "*\tStashPane\nstash --preset basic\t-\nwindow\t-\n",
    );
    let base = sb.commit_all(&sb.seat, "test: harness fixture", &[]);
    sb.write(
        &sb.seat,
        "crates/xtask/src/verify/mod.rs",
        "pub fn run() { return; }\n",
    );
    sb.commit_all(&sb.seat, "fix(verify): harness behavior", &[]);
    let red = "verify window";
    // Past its red, so that what ran is what the change owed.
    let (ok, text) = sb.gate(
        &sb.seat,
        &["--main", &base, "--keep-going"],
        &[("PGGDEV_GATE_FAKE_FAIL", red)],
    );
    assert!(!ok && text.contains("nothing stamped"), "{text}");
    let ran = sb.ran();
    ran.holds(&[
        red,
        "verify stash --preset basic",
        "verify-linux stash --preset basic",
    ]);
}

/// A singleton stands in no item tree, so no run reports it; the app's
/// Rust is the binary every verb runs.
#[test]
fn a_singleton_and_the_apps_rust_owe_every_registered_line() {
    let sb = Sandbox::new("qml-unnameable");
    let lines = "*\tStashPane\nstash --preset basic\t-\nwindow --preset basic\t-\n";
    let both = [
        "verify stash --preset basic",
        "verify window --preset basic",
        "verify-linux stash --preset basic",
    ];
    sb.write(&sb.seat, "crates/xtask/verb-lines.txt", lines);
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/Theme.qml",
        "pragma Singleton\nQtObject {\n    property int gap: 4\n}\n",
    );
    sb.commit_all(&sb.seat, "feat(app-ui): a gap", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let ran = sb.ran();
    ran.holds(&both);

    sb.write(
        &sb.seat,
        "crates/platitude-app/src/models.rs",
        "use platitude_core::stash;\npub struct StashModel;\n#[qobject]\nimpl StashModel {}\n\
         #[cfg(test)]\nmod tests {\n    #[test]\n    fn m() { let _ = 2; }\n}\n",
    );
    sb.commit_all(&sb.seat, "feat(app): a model", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let ran = sb.ran();
    ran.holds(&both);
}

#[test]
fn a_qtest_file_owes_the_qml_runner_and_nothing_the_app_is_built_for() {
    let sb = Sandbox::new("qmltest");
    sb.write(
        &sb.seat,
        "crates/platitude-app/tests/qml/tst_probe.qml",
        "import QtTest\nItem {\n    TestCase { name: \"Probe\" }\n}\n",
    );
    sb.commit_all(&sb.seat, "test(app-ui): probe", &[]);
    sb.gate_ok(&sb.seat, &[]);
    // A runner of its own: no census owes it a verb and nothing is built.
    let ran = without_always(&sb.ran());
    assert_eq!(ran, set(&["qmltest", "qmltest-linux"]));

    // The qmldir declares the singletons the tests resolve through. The
    // file above goes, so only this stands against main.
    std::fs::remove_file(sb.seat.join("crates/platitude-app/tests/qml/tst_probe.qml")).expect("rm");
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/qmldir",
        "module platitude.ui\nsingleton Theme 1.0 Theme.qml\nMain 1.0 Main.qml\nX 1.0 X.qml\n",
    );
    sb.commit_all(&sb.seat, "chore(app-ui): declare X", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let ran = without_always(&sb.ran());
    assert_eq!(ran, set(&["qmltest", "qmltest-linux"]));

    // The runner does not read their README: nothing is owed.
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/qmldir",
        "module platitude.ui\nsingleton Theme 1.0 Theme.qml\nMain 1.0 Main.qml\n",
    );
    sb.write(
        &sb.seat,
        "crates/platitude-app/tests/qml/README.md",
        "# how they are run\n",
    );
    sb.commit_all(&sb.seat, "docs: how they are run", &[]);
    let text = sb.gate_ok(&sb.seat, &[]);
    assert!(text.contains("no step reads these"), "{text}");
    let ran = without_always(&sb.ran());
    assert!(ran.is_empty(), "{ran:?}");

    // A helper beside them is what the tests that import it read: it owes
    // the runner as they do.
    sb.write(
        &sb.seat,
        "crates/platitude-app/tests/qml/painted.js",
        ".pragma library\nfunction ink() { return 1 }\n",
    );
    sb.commit_all(&sb.seat, "test(app-ui): a helper the tests share", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let ran = without_always(&sb.ran());
    assert_eq!(ran, set(&["qmltest", "qmltest-linux"]));

    // The staging is what a run resolves through; nothing else exercises
    // a change to the runner.
    sb.write(
        &sb.seat,
        "crates/xtask/src/qmltest/mod.rs",
        "pub fn run() { let _ = 1; }\n",
    );
    sb.commit_all(&sb.seat, "fix(xtask): stage it differently", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let ran = sb.ran();
    ran.holds(&["qmltest", "qmltest-linux"]);
}

#[test]
fn a_component_worn_as_another_s_root_is_covered_by_the_one_wearing_it() {
    let sb = Sandbox::new("worn");
    // `StashPane` is what every line shows (`Main` composes it), and this
    // is one.
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/Bar.qml",
        "Item {\n    property int x: 1\n}\n",
    );
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/StashPane.qml",
        "Bar {\n    x: 2\n}\n",
    );
    sb.commit_all(&sb.seat, "feat(app-ui): a bar under the pane", &[]);
    let text = sb.gate_ok(&sb.seat, &[]);
    // Nothing in an item tree ever answers to `Bar` — the line that shows
    // the pane is the line that shows it.
    assert!(!text.contains("no registered line shows"), "{text}");
    let ran = sb.ran();
    assert!(ran.contains("verify stash --preset basic"), "{ran:?}");
}

/// A component no row promises is one no green is evidence of, so the
/// gate stops by its name: a popup until a line names it, a composed part
/// until the `*` row does — what `Main` composes is no promise by itself.
#[test]
fn a_component_no_registered_line_shows_stops_the_gate_by_name() {
    let sb = Sandbox::new("uncovered");
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/Extra.qml",
        "Popup {}\n",
    );
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/Plain.qml",
        "Item {}\n",
    );
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/Main.qml",
        "Item {\n    StashPane {}\n    Plain {}\n    Extra {}\n}\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        "*\tStashPane Plain\nstash --preset basic\t-\n",
    );
    sb.commit_all(&sb.seat, "feat(app-ui): extra", &[]);
    let (ok, text) = sb.gate(&sb.seat, &[], &[]);
    assert!(!ok, "{text}");
    // Main.qml and Plain.qml are in the plan's list of changed files too:
    // only the refusal's own list says which components no line shows.
    let refused = text
        .split_once(
            "no registered line brings these components up, so the gate cannot pass them:\n",
        )
        .and_then(|(_, rest)| rest.split_once("\nName each one"))
        .map(|(named, _)| named)
        .unwrap_or_else(|| panic!("no refusal by name: {text}"));
    assert!(
        refused.contains("ui/Extra.qml")
            && !refused.contains("ui/Main.qml")
            && !refused.contains("ui/Plain.qml"),
        "{refused}"
    );
    assert!(
        text.contains("crates/xtask/verb-lines.txt") && text.contains("cargo xtask verify-ui"),
        "the way out names the table and the run: {text}"
    );
    // The table is asked before anything runs, so `--verb` of a line the
    // table does not hold is refused, not a way out.
    let (ok, text) = sb.gate(&sb.seat, &["--verb", "extra"], &[]);
    assert!(
        !ok && text.contains("--verb \"extra\" is not a registered line"),
        "{text}"
    );
    assert!(sb.ran().is_empty());
    // Named on a row, the popup is shown by that line.
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        "*\tStashPane Plain\nstash --preset basic\t-\nextra\tExtra\n",
    );
    sb.commit_all(&sb.seat, "test: the line that opens it", &[]);
    sb.gate_ok(&sb.seat, &[]);
    assert!(sb.ran().contains("verify extra"));
    // A singleton is never owed a line.
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/Theme.qml",
        "pragma Singleton\nQtObject { property int x: 1 }\n",
    );
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/Main.qml",
        "Item {\n    StashPane {}\n    Plain {}\n}\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        "*\tStashPane Plain\nstash --preset basic\t-\n",
    );
    std::fs::remove_file(sb.seat.join("crates/platitude-app/src/ui/Extra.qml")).expect("rm");
    sb.commit_all(&sb.seat, "feat(app-ui): theme", &[]);
    sb.gate_ok(&sb.seat, &[]);
}

/// A row that is no line's: no step runs, and the file is left as it was.
#[test]
fn a_table_that_cannot_be_read_whole_stops_the_gate_by_its_row() {
    let sb = Sandbox::new("lines-rows");
    let lines = "# lines\nstash --preset basic\t-\n\
                 stash --preset basic\tStashPane\n";
    sb.write(&sb.seat, "crates/xtask/verb-lines.txt", lines);
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/StashPane.qml",
        "Item {\n    property var model: StashModel\n    property int x: 1\n}\n",
    );
    sb.commit_all(&sb.seat, "feat(app-ui): a line registered twice", &[]);
    let (ok, text) = sb.gate(&sb.seat, &[], &[]);
    assert!(!ok, "{text}");
    assert!(
        text.contains("crates/xtask/verb-lines.txt:3: \"stash --preset basic\" again"),
        "{text}"
    );
    assert!(sb.ran().is_empty());
    assert_eq!(
        std::fs::read_to_string(sb.seat.join("crates/xtask/verb-lines.txt")).expect("the table"),
        lines
    );
}

#[test]
fn an_xtask_change_leaves_the_app_alone_and_runs_on_both_sides() {
    let sb = Sandbox::new("xtask");
    sb.write(
        &sb.seat,
        "crates/xtask/src/seats.rs",
        "pub fn seat() {}\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn x() {}\n}\n",
    );
    sb.commit_all(&sb.seat, "feat(xtask): seats", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let ran = without_always(&sb.ran());
    assert_eq!(
        ran,
        set(&[
            "clippy xtask",
            "clippy-linux xtask",
            "test xtask 1",
            "test xtask 1 linux",
        ])
    );
}

/// A module declared for Windows alone is no code of the container's: a
/// change to it owes the container nothing, and the host what it owes
/// wherever the host compiles it.
#[test]
fn a_module_compiled_on_windows_alone_owes_the_container_nothing() {
    let sb = Sandbox::new("windows-only");
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/main.rs",
        "mod models;\n#[cfg(windows)]\nmod win32;\nfn main() {}\n",
    );
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/models.rs",
        "use platitude_core::stash;\n#[cfg(windows)]\nuse crate::win32;\npub struct StashModel;\n\
         #[qobject]\nimpl StashModel {}\n",
    );
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/win32.rs",
        "pub fn frame() {}\n",
    );
    let base = sb.commit_all(&sb.seat, "feat(app): a frame of Windows'", &[]);
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/win32.rs",
        "pub fn frame() { let _ = 1; }\n",
    );
    sb.commit_all(&sb.seat, "fix(app): the frame", &[]);
    sb.gate_ok(&sb.seat, &["--main", &base]);
    let ran = without_always(&sb.ran());
    let on_the_container: Vec<&String> = ran
        .iter()
        .filter(|id| id.contains("linux") || *id == "bare")
        .collect();
    assert!(on_the_container.is_empty(), "{on_the_container:?}");
    if cfg!(windows) {
        ran.holds(&["clippy platitude-app", "verify stash --preset basic"]);
    } else {
        assert!(ran.is_empty(), "{ran:?}");
    }
}

/// The graph is read off the tree, so a removed source has no readers it
/// can name (`Main.qml` naming the pane resolves to nothing): everything
/// is the one reach that cannot miss them.
#[test]
fn a_source_taken_out_of_the_tree_owes_everything() {
    let sb = Sandbox::new("gone");
    std::fs::remove_file(sb.seat.join("crates/platitude-app/src/ui/StashPane.qml")).expect("rm");
    sb.commit_all(&sb.seat, "refactor(app-ui): drop the pane", &[]);
    let text = sb.gate_ok(&sb.seat, &["--dry-run"]);
    assert!(
        text.contains("everything (crates/platitude-app/src/ui/StashPane.qml is gone"),
        "{text}"
    );
    sb.gate_ok(&sb.seat, &[]);
    let ran = without_always(&sb.ran());
    ran.holds(&[
        "shipped",
        "verify stash --preset basic",
        "test xtask (all)",
        "clippy platitude-app",
    ]);
}

/// Unlike a source: nothing outside its binary can name it, and the root
/// that declared it changes with it.
#[test]
fn a_test_taken_out_of_its_binary_owes_that_binary_and_nothing_else() {
    let sb = Sandbox::new("test-gone");
    std::fs::remove_file(
        sb.seat
            .join("crates/platitude-core/tests/it/refs_integration.rs"),
    )
    .expect("rm");
    sb.write(
        &sb.seat,
        "crates/platitude-core/tests/it/main.rs",
        "mod support;\nmod stash_integration;\n",
    );
    sb.commit_all(&sb.seat, "test(core): drop the refs tests", &[]);
    let text = sb.gate_ok(&sb.seat, &["--dry-run"]);
    assert!(!text.contains("everything"), "{text}");
    sb.gate_ok(&sb.seat, &[]);
    let ran = without_always(&sb.ran());
    assert_eq!(
        ran,
        set(&[
            "bare",
            "clippy platitude-core",
            "clippy-linux platitude-core",
            "test it (all)",
            "test it (all) linux",
        ])
    );
}

/// git's rename detection would list the new name alone, and readers of
/// the old one would never be reached: read with renames off.
#[test]
fn a_renamed_source_is_seen_to_have_gone() {
    let sb = Sandbox::new("renamed");
    let pane = sb.seat.join("crates/platitude-app/src/ui/StashPane.qml");
    let text = std::fs::read_to_string(&pane).expect("the pane");
    std::fs::remove_file(&pane).expect("rm");
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/StashPanel.qml",
        &text,
    );
    sb.commit_all(&sb.seat, "refactor(app-ui): rename the pane", &[]);
    let text = sb.gate_ok(&sb.seat, &["--dry-run"]);
    assert!(
        text.contains("everything (crates/platitude-app/src/ui/StashPane.qml is gone"),
        "{text}"
    );
}

/// What the tier table moves (`verb-tiers.txt`): before a merge a whole
/// line waits, a twin never runs, and only a fonts line goes to the
/// container; the whole gate owes every line but the twin on both sides.
#[test]
fn the_tier_table_says_which_lines_each_gate_owes_and_where() {
    let sb = Sandbox::new("tiers");
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        "*\tStashPane\nstash --preset basic\t-\n\
         stash-menu --preset basic\t-\n\
         stash-twin --preset basic\t-\n\
         stash-open --preset basic\t-\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/verb-tiers.txt",
        "fonts\tstash --preset basic\t-\tboth sides\n\
         whole\tstash-menu --preset basic\tstash --preset basic\tpicture: the menu standing\n\
         twin\tstash-twin --preset basic\tstash --preset basic\tthe same run\n",
    );
    sb.write_pane(&sb.seat, 4);
    sb.commit_all(&sb.seat, "feat(app-ui): pane", &[]);
    let text = sb.gate_ok(&sb.seat, &["--dry-run"]);
    assert!(
        text.contains("verbs: 2 selected, 1 of them on the container too; 2 left"),
        "{text}"
    );
    sb.gate_ok(&sb.seat, &[]);
    let verbs: BTreeSet<String> = sb
        .ran()
        .into_iter()
        .filter(|id| id.starts_with("verify"))
        .collect();
    assert_eq!(
        verbs,
        set(&[
            "verify stash --preset basic",
            "verify-linux stash --preset basic",
            "verify stash-open --preset basic",
        ])
    );
    let whole = sb.gate_ok(&sb.seat, &["--whole", "--dry-run"]);
    for owed in [
        "[host ] verify stash-menu --preset basic",
        "[linux] verify-linux stash-menu --preset basic",
        "[linux] verify-linux stash-open --preset basic",
    ] {
        assert!(
            whole.contains(owed),
            "{owed} not owed by the whole gate: {whole}"
        );
    }
    assert!(
        !whole.contains("stash-twin"),
        "a twin is owed by no gate: {whole}"
    );
}

/// Waiting for the whole gate would leave that component with no run
/// before the merge.
#[test]
fn a_whole_line_that_alone_shows_a_reached_component_is_owed_before_the_merge() {
    let sb = Sandbox::new("tiers-alone");
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/auto/PerfDriver.qml",
        "Item {}\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        "*\tStashPane\nstash --preset basic\t-\n\
         perf none --preset perf\tPerfDriver\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/verb-tiers.txt",
        "whole\tperf none --preset perf\t-\tperf: the perf tool walks it\n",
    );
    let base = sb.commit_all(&sb.seat, "test: a perf driver", &[]);
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/auto/PerfDriver.qml",
        "Item { width: 1 }\n",
    );
    sb.commit_all(&sb.seat, "fix(auto): the perf driver", &[]);
    let text = sb.gate_ok(&sb.seat, &["--main", &base, "--dry-run"]);
    assert!(
        text.contains("[host ] verify perf none --preset perf"),
        "the perf driver's one witness waits for nobody: {text}"
    );
    assert!(!text.contains("verify-linux perf"), "{text}");
}

/// The path the real tree has: the QtTest runner reads the QtTest tree,
/// and the harness is built with the runner. A QtTest change reaches the
/// harness as data a tool reads, which is no change to the harness or to
/// the code clippy reads; the runner's own tests may read the data. A
/// change to code the harness is built with still owes every recorded
/// line (`graph::Carried`).
#[test]
fn a_qtest_change_reaches_the_harness_as_data_and_owes_no_verb() {
    let sb = Sandbox::new("harness-as-data");
    sb.write(
        &sb.seat,
        "crates/xtask/src/main.rs",
        "mod qmltest;\nmod seats;\nmod verify;\nfn main() {}\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/src/qmltest/mod.rs",
        "pub fn run() -> &'static str { \"crates/platitude-app/tests/qml\" }\n\
         #[cfg(test)]\nmod tests {\n    #[test]\n    fn q() { assert!(!super::run().is_empty()) }\n}\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/src/seats.rs",
        "pub fn seat() {}\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn x() {}\n}\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/src/verify/mod.rs",
        "use crate::{qmltest, seats};\npub fn run() { qmltest::run(); seats::seat(); }\n",
    );
    sb.write(
        &sb.seat,
        "crates/platitude-app/tests/qml/tst_probe.qml",
        "import QtTest\nItem {\n    TestCase { name: \"Probe\" }\n}\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        "*\tStashPane\nstash --preset basic\t-\nwindow\t-\n",
    );
    let base = sb.commit_all(&sb.seat, "test: harness fixture", &[]);

    sb.write(
        &sb.seat,
        "crates/platitude-app/tests/qml/tst_probe.qml",
        "import QtTest\nItem {\n    TestCase { name: \"Probe\"; function test_it() {} }\n}\n",
    );
    sb.commit_all(&sb.seat, "test(app-ui): probe", &[]);
    sb.gate_ok(&sb.seat, &["--main", &base]);
    let ran = without_always(&sb.ran());
    // The runner is in reach as a reader of the data: its own tests run,
    // its crate's clippy does not (no code of it moved); no verb, and
    // nothing the app is built for.
    assert_eq!(
        ran,
        set(&[
            "qmltest",
            "qmltest-linux",
            "test xtask 1",
            "test xtask 1 linux",
        ])
    );

    sb.write(
        &sb.seat,
        "crates/xtask/src/seats.rs",
        "pub fn seat() { let _ = 1; }\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn x() {}\n}\n",
    );
    sb.commit_all(&sb.seat, "fix(xtask): what the harness is built with", &[]);
    sb.gate_ok(&sb.seat, &["--main", &base]);
    let ran = without_always(&sb.ran());
    // The branch's reach holds the runner's tests as well as the seat's.
    ran.holds(&[
        "clippy xtask",
        "test xtask 2",
        "verify stash --preset basic",
        "verify-linux stash --preset basic",
        "verify window",
    ]);
}

/// The other path the real tree has: a tool reads the app's source tree,
/// so a core change reaches the tool as data through the app. The tool's
/// own tests are owed (they may read the data); its crate's clippy is not
/// planned at all, since no code of it moved (`graph::Carried`).
#[test]
fn a_product_change_reaching_a_tool_as_data_owes_its_tests_and_no_clippy() {
    let sb = Sandbox::new("tool-as-data");
    sb.write(
        &sb.seat,
        "crates/xtask/src/main.rs",
        "mod qmltest;\nmod seats;\nfn main() { seats::seat(); }\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/src/seats.rs",
        "pub fn seat() -> &'static str { \"crates/platitude-app/src\" }\n\
         #[cfg(test)]\nmod tests {\n    #[test]\n    fn s() { assert!(!super::seat().is_empty()) }\n}\n",
    );
    let base = sb.commit_all(&sb.seat, "test: a tool that reads the app", &[]);
    sb.write(
        &sb.seat,
        "crates/platitude-core/src/stash.rs",
        "pub fn stash() { let _ = 1; }\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn t() { stash() }\n}\n",
    );
    sb.commit_all(&sb.seat, "feat(core): stash", &[]);
    let text = sb.gate_ok(&sb.seat, &["--main", &base, "--dry-run"]);
    assert!(
        text.contains("crates/xtask/src/seats.rs") && !text.contains("clippy xtask"),
        "{text}"
    );
    sb.gate_ok(&sb.seat, &["--main", &base]);
    let ran = without_always(&sb.ran());
    ran.holds(&[
        "clippy platitude-core",
        "clippy platitude-app",
        "test xtask 1",
        "test xtask 1 linux",
    ]);
    ran.lacks(&["clippy xtask", "clippy-linux xtask"]);
}

/// An unreadable tier table is no empty table: empty, the selected lines
/// would all be the host's and none the container's. The gate stops
/// before its first step, and says which file.
#[test]
fn a_tier_table_that_cannot_be_read_stops_the_gate_before_anything_runs() {
    let sb = Sandbox::new("tiers-unread");
    let table = sb.seat.join("crates/xtask/verb-tiers.txt");
    sb.write_pane(&sb.seat, 6);
    std::fs::write(&table, b"fonts\tstash --preset basic\t-\t\xff\n").expect("bytes");
    sb.commit_all(&sb.seat, "chore: a table that is not text", &[]);
    let (ok, text) = sb.gate(&sb.seat, &[], &[]);
    assert!(
        !ok && text.contains("verb-tiers.txt") && text.contains("UTF-8"),
        "{text}"
    );
    assert!(
        sb.ran().is_empty(),
        "a plan that could not be made ran something"
    );

    sb.git_ok(&sb.seat, &["rm", "-q", "crates/xtask/verb-tiers.txt"]);
    sb.commit_all(&sb.seat, "chore: no table", &[]);
    let (ok, text) = sb.gate(&sb.seat, &[], &[]);
    assert!(!ok && text.contains("verb-tiers.txt"), "{text}");
    assert!(
        sb.ran().is_empty(),
        "a plan that could not be made ran something"
    );

    // The table back, the line goes to both sides as it says.
    sb.write(
        &sb.seat,
        "crates/xtask/verb-tiers.txt",
        "fonts\tstash --preset basic\t-\tthe sandbox's line on both sides\n",
    );
    sb.commit_all(&sb.seat, "chore: the table back", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let ran = sb.ran();
    ran.holds(&[
        "verify stash --preset basic",
        "verify-linux stash --preset basic",
    ]);
}

/// A run goes through code outside the harness's directories (the Qt it
/// finds): a change there owes every line, and the lines' keys see it, so
/// no green from before answers for it.
#[test]
fn code_a_run_calls_outside_the_harness_moves_every_lines_key() {
    let sb = Sandbox::new("harness-calls");
    sb.write(
        &sb.seat,
        "crates/xtask/src/main.rs",
        "mod demo;\nmod qmltest;\nmod qt;\nmod seats;\nmod verify;\nfn main() {}\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/src/verify/mod.rs",
        "mod run;\npub fn judge() {}\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/src/verify/run.rs",
        "pub fn run() { crate::qt::offscreen_fonts(); }\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/src/qt.rs",
        "pub fn offscreen_fonts() { let _ = 1; }\n",
    );
    sb.commit_all(&sb.seat, "feat(xtask): a run finds its Qt", &[]);
    sb.gate_ok(&sb.seat, &[]);
    assert!(sb.ran().contains("verify stash --preset basic"));
    sb.write(
        &sb.seat,
        "crates/xtask/src/qt.rs",
        "pub fn offscreen_fonts() { let _ = 2; }\n",
    );
    sb.commit_all(&sb.seat, "fix(xtask): another font directory", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let ran = sb.ran();
    assert!(
        ran.contains("verify stash --preset basic")
            && ran.contains("verify-linux stash --preset basic")
            && ran.contains("shot-check")
            && ran.contains("records-check"),
        "{ran:?}"
    );
}

/// The app is linted against the core it calls: a change to the core
/// moves the app's clippy key.
#[test]
fn a_change_to_a_crate_another_reads_moves_the_readers_clippy_key() {
    let sb = Sandbox::new("clippy-deps");
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/models.rs",
        "use platitude_core::stash;\npub struct StashModel;\n#[qobject]\nimpl StashModel {\n    \
         fn moved() {}\n}\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn m() {}\n}\n",
    );
    sb.commit_all(&sb.seat, "feat(app): the model moved", &[]);
    sb.gate_ok(&sb.seat, &[]);
    assert!(sb.ran().contains("clippy platitude-app"));
    sb.write(
        &sb.seat,
        "crates/platitude-core/src/stash.rs",
        "#[must_use]\npub fn stash() {}\n#[cfg(test)]\nmod tests {\n    use super::*;\n    \
         #[test]\n    fn t() { stash() }\n}\n",
    );
    sb.commit_all(&sb.seat, "feat(core): the stash is used", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let ran = sb.ran();
    assert!(ran.contains("clippy platitude-app"), "{ran:?}");
}

/// What a QtTest loads under the app's tests/ is no component: it owes
/// its runner, not a line.
#[test]
fn a_file_a_qtest_loads_owes_no_verb() {
    let sb = Sandbox::new("qtest-loads");
    sb.write(
        &sb.seat,
        "crates/platitude-app/tests/loads/Plain.qml",
        "Item {}\n",
    );
    sb.commit_all(&sb.seat, "test(app): a file a QtTest loads", &[]);
    let text = sb.gate_ok(&sb.seat, &["--dry-run"]);
    assert!(!text.contains("verify "), "{text}");
}
