use super::{Carried, Graph, Reach, clippy_steps, holds_periodic, sort};
use crate::gate::graph::Module;

/// A crate the product reaches only as data a tool reads owes no
/// clippy; the crate the change is code of does. The same reach sorts
/// both into `rust_in`, which the tests select from.
#[test]
fn clippy_is_owed_by_a_crate_the_change_reaches_as_code_alone() {
    let module = |package: &str, has_tests: bool| Module {
        krate: package.replace('-', "_"),
        path: vec!["probe".to_string()],
        package: package.to_string(),
        test_binary: None,
        has_tests,
    };
    let mut g = Graph::default();
    let core = format!("crates/{}/src/probe.rs", "platitude-core");
    let tool = format!("crates/{}/src/probe_reader.rs", "xtask");
    g.modules
        .insert(core.clone(), module("platitude-core", false));
    g.modules.insert(tool.clone(), module("xtask", true));
    let reach: Reach = [
        (core, Carried::Whole),
        (tool.clone(), Carried::AsProductFile),
    ]
    .into_iter()
    .collect();
    let sorted = sort(&g, &reach, false);
    assert!(sorted.rust_in.contains_key("xtask"));
    assert_eq!(sorted.unit_files["xtask"], vec![tool]);
    let ids: Vec<String> = clippy_steps(&g, &sorted)
        .into_iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(
        ids,
        ["clippy platitude-core", "clippy-linux platitude-core"]
    );

    // Handed whole by any path, the crate is owed again.
    let both: Reach = reach
        .into_keys()
        .map(|file| (file, Carried::Whole))
        .collect();
    let ids: Vec<String> = clippy_steps(&g, &sort(&g, &both, false))
        .into_iter()
        .map(|s| s.id)
        .collect();
    assert!(ids.contains(&"clippy xtask".to_string()), "{ids:?}");
}

/// Inline and declared both count; a module that only starts with the
/// word does not.
#[test]
fn a_periodic_module_is_found_by_its_declaration() {
    assert!(holds_periodic(
        "fn a() {}\nmod periodic {\n    use super::*;\n}\n"
    ));
    assert!(holds_periodic("    mod periodic;\n"));
    assert!(!holds_periodic("mod periodic_helpers;\n"));
    assert!(!holds_periodic("// see mod periodic in merge_tools.rs\n"));
}

/// The spelling is also a stamp's key, so a change here re-runs every
/// step once (`gate::stamp`).
#[test]
fn the_runners_steps_are_spelled_locked() {
    assert_eq!(
        super::xtask(&["structure"]),
        ["cargo", "run", "--locked", "-p", "xtask", "--", "structure"]
    );
}

/// Qt's runner reads neither cargo directory nor the release, so its
/// two steps run beside both chains (`gate::sides::side`); a step is
/// in neither group unless it says so, and the always-steps run ahead
/// of everything.
#[test]
fn the_qt_runner_runs_beside_both_chains() {
    let reads = super::QmlTestReads::default();
    let qml = super::qmltest_steps(&reads, &Reach::default(), &[], true, false);
    let ids: Vec<&str> = qml.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["qmltest", "qmltest-linux"]);
    assert!(qml.iter().all(|s| s.beside && !s.release), "{ids:?}");
    assert!(
        super::always_steps()
            .iter()
            .all(|s| !s.beside && !s.release)
    );
}

/// The one-process run of every file is owed by the whole gate alone,
/// on both sides and beside both chains like the runs apart; a plan of
/// everything that was not asked for by name — a version move raising a
/// pre-merge gate to the whole tier — leaves it out.
#[test]
fn the_one_process_run_is_the_whole_gates_alone() {
    let reads = super::QmlTestReads::default();
    let whole = super::qmltest_steps(&reads, &Reach::default(), &[], true, true);
    let ids: Vec<&str> = whole.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "qmltest",
            "qmltest-linux",
            "qmltest-together",
            "qmltest-together-linux"
        ]
    );
    assert!(whole.iter().all(|s| s.beside && !s.release), "{ids:?}");
    let together: Vec<&super::Step> = whole.iter().filter(|s| s.id.contains("together")).collect();
    assert_eq!(together[0].side, super::Side::Host);
    assert_eq!(together[1].side, super::Side::Linux);
    assert!(
        together
            .iter()
            .all(|s| s.command.ends_with(&["--together".to_string()]))
    );
    assert_eq!(together[0].inputs, whole[0].inputs);
    assert_eq!(together[1].inputs, whole[1].inputs);
    let raised = super::qmltest_steps(&reads, &Reach::default(), &[], true, false);
    assert!(raised.iter().all(|s| !s.id.contains("together")));
}

/// A key is the closure walked from an entry named here, and a name no
/// file stands under walks nowhere: the step would keep its green over
/// every change to the code it runs.
#[test]
fn every_entry_a_key_is_walked_from_stands_in_the_tree() {
    let root = crate::tree::workspace_root();
    let entries = [
        super::QMLTEST.to_string(),
        super::xtask_main(),
        super::launcher_run(),
        super::shipped_run(),
        super::verify_run(),
        super::shot_check(),
        super::records_check(),
    ];
    for entry in entries.into_iter().chain(super::record_of_a_wedge()) {
        assert!(root.join(&entry).is_file(), "{entry}");
    }
}

/// The boundaries as this tree draws them: the runner as built holds
/// Qt's selection and its pin and none of the product's Rust, which
/// only what its tests read leads to; the tests load the harness's
/// module by relative import; the container adds the image and its
/// launcher, and nothing that only schedules the run.
#[test]
fn a_qml_test_run_reads_its_runner_as_built_and_what_crosses_into_it() {
    let root = crate::tree::workspace_root();
    let g = crate::gate::graph::build(&root).expect("the graph of this tree");
    let reads = super::qmltest_reads(&g, &root);
    let (ui, tests) = super::qml_dirs();
    let qt = format!("{}/{}", "crates/xtask/src", "qt.rs");
    let main = super::xtask_main();
    let entry = format!("{}/{}", "crates/xtask/src", "entry.rs");
    let startup = format!("{}/{}", "crates/xtask/src/verify", "git_shim.rs");
    let runner = [
        super::QMLTEST,
        main.as_str(),
        entry.as_str(),
        startup.as_str(),
        qt.as_str(),
        crate::qt::PIN,
    ];
    for named in runner.iter().chain(&super::CARGO) {
        assert!(reads.runner.contains(*named), "{named}: {:?}", reads.runner);
    }
    for named in [&ui, &tests] {
        assert!(
            reads.process.contains(named),
            "{named}: {:?}",
            reads.process
        );
    }
    let elsewhere: Vec<&String> = reads
        .runner
        .iter()
        .filter(|f| f.ends_with(".rs") && !f.starts_with("crates/xtask/src/"))
        .collect();
    assert!(elsewhere.is_empty(), "{elsewhere:?}");
    assert!(
        g.inputs(&[super::QMLTEST.to_string()]).len() > reads.runner.len(),
        "the closure its tests read is wider"
    );
    let harness = format!("crates/{}/src/auto", "platitude-app");
    assert!(reads.process.contains(&harness), "{:?}", reads.process);
    let module = super::launcher();
    assert!(reads.container.contains(&super::launcher_run()));
    assert!(reads.container.contains(&format!("{module}/container.rs")));
    let their_tests = format!("{module}/testkit.rs");
    assert!(
        g.inputs(&[super::launcher_run()]).contains(&their_tests),
        "the launcher's closure holds what only its tests read"
    );
    assert!(!reads.container.contains(&their_tests));
    let outside: Vec<&String> = reads
        .container
        .iter()
        .filter(|f| !super::under(f, &module) && !super::IMAGE.contains(&f.as_str()))
        .collect();
    assert!(outside.is_empty(), "{outside:?}");
}
