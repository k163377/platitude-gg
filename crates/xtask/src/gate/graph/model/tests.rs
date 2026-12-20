use super::{Carried, Graph, Module, is_product};
use crate::gate::graph::build;

#[test]
fn markdown_never_enters_a_test_or_directory_dependency() {
    let mut graph = Graph::default();
    for reader in ["src/notice.rs", "src/"] {
        for document in ["docs/rules.md", "src/README.MD"] {
            graph.edge(reader, document);
        }
    }
    assert!(graph.deps.is_empty());
    graph.edge("src/notice.rs", "src/fixtures.md/");
    assert!(graph.deps["src/notice.rs"].contains("src/fixtures.md/"));
    graph.edge("src/notice.rs", "src/input.txt");
    assert!(graph.deps["src/notice.rs"].contains("src/input.txt"));
}

/// The graph `code` and `data` draw, read both ways, with the
/// integration binaries' modules named.
fn drawn(code: &[(&str, &str)], data: &[(&str, &str)], sandboxed: &[&str]) -> Graph {
    let mut g = Graph::default();
    for (from, to) in code {
        g.edge(from, to);
    }
    for (from, to) in data {
        g.data_edge(from, to);
    }
    for file in sandboxed {
        g.modules.insert(
            (*file).to_string(),
            Module {
                krate: "probe".to_string(),
                path: Vec::new(),
                package: "probe".to_string(),
                test_binary: Some("probe".to_string()),
                has_tests: true,
            },
        );
    }
    for (from, to) in g.deps.clone() {
        for target in to {
            g.rdeps.entry(target).or_default().insert(from.clone());
        }
    }
    g
}

/// What still reaches the binary: the tool's own code, a file outside
/// the product, and a product change the binary's own crate compiles in.
#[test]
fn a_product_file_read_off_the_disk_stops_at_an_integration_binary() {
    // Spelled in pieces and named after nothing on disk, so that this
    // file reads none of them.
    let qml = format!("crates/{}/src/ui/Probe.qml", "platitude-app");
    let ui = format!("crates/{}/src/ui/", "platitude-app");
    let core = format!("crates/{}/src/probe.rs", "platitude-core");
    let core_it = format!("crates/{}/tests/probe/main.rs", "platitude-core");
    let tool = format!("crates/{}/src/probe_reader.rs", "xtask");
    let bin = format!("crates/{}/src/probe_main.rs", "xtask");
    let shooter = format!("crates/{}/tests/probe/main.rs", "xtask");
    let script = format!("{}/probe-hook", ".githooks");
    let g = drawn(
        &[(&bin, &tool), (&core_it, &core)],
        &[
            (&ui, &qml),
            (&tool, &ui),
            (&tool, &script),
            (&shooter, &bin),
        ],
        &[&shooter, &core_it],
    );
    let reach =
        |changed: &[&String]| g.reach(&changed.iter().map(|f| (*f).clone()).collect::<Vec<_>>());
    let from_the_product = reach(&[&qml]);
    for owed in [&ui, &tool, &bin] {
        assert!(
            from_the_product.contains_key(owed),
            "{owed}: {from_the_product:?}"
        );
    }
    // The directory holds the file as it stands; the tool reads the
    // product's files, and its own code is not built from them.
    assert_eq!(from_the_product[&ui], Carried::AsData);
    assert_eq!(from_the_product[&tool], Carried::AsProductFile);
    assert_eq!(from_the_product[&bin], Carried::AsProductFile);
    assert!(
        !from_the_product.contains_key(&shooter),
        "a sandboxed binary is no reader of the product's files: {from_the_product:?}"
    );
    // The binary reads the hook off the real tree and runs the tool:
    // both reach it, as data — its own code is not built from either.
    for changed in [&script, &tool] {
        assert_eq!(
            reach(&[changed]).get(&shooter),
            Some(&Carried::AsData),
            "{changed} is read or run by the binary itself"
        );
    }
    assert_eq!(reach(&[&tool])[&bin], Carried::Whole, "built from it");
    assert_eq!(reach(&[&script])[&bin], Carried::AsData);
    assert!(reach(&[&core]).contains_key(&core_it), "compiled in");
    // Handed on more by one path, the binary is owed whatever else
    // handed the same file less.
    let both = reach(&[&qml, &tool]);
    assert!(both.contains_key(&shooter));
    assert_eq!(both[&tool], Carried::Whole);
    assert_eq!(both[&shooter], Carried::AsData);
    assert_eq!(
        g.why(&[qml.clone(), tool.clone()], &shooter),
        Some(vec![tool.clone(), bin.clone(), shooter.clone()])
    );
    assert_eq!(g.why(std::slice::from_ref(&qml), &shooter), None);

    // The stop read back: a binary's key names what would reach it.
    let inputs =
        |files: &[&String]| g.inputs(&files.iter().map(|f| (*f).clone()).collect::<Vec<_>>());
    let of_the_shooter = inputs(&[&shooter]);
    for named in [&bin, &tool, &script] {
        assert!(
            of_the_shooter.contains(named),
            "{named}: {of_the_shooter:?}"
        );
    }
    for spared in [&ui, &qml] {
        assert!(
            !of_the_shooter.contains(spared),
            "{spared} is the sandbox's to lay out: {of_the_shooter:?}"
        );
    }
    // A tool's own tests may read the data: nothing stops before them.
    let of_the_tool = inputs(&[&tool]);
    for named in [&ui, &qml, &script] {
        assert!(of_the_tool.contains(named), "{named}: {of_the_tool:?}");
    }
    // Compiled in, the product is the binary's own.
    assert!(inputs(&[&core_it]).contains(&core));
}

/// The same stop on the tree as it stands; the hook script the sandbox
/// tests copy off the real tree still reaches them.
#[test]
fn the_apps_window_owes_the_composition_tests_and_not_the_gates_sandbox() {
    let root = crate::tree::workspace_root();
    let g = build(&root).expect("the graph of this tree");
    let window = format!("crates/{}/src/ui/{}.qml", "platitude-app", "Main");
    let reach = g.reach(&[window]);
    assert_eq!(
        reach.get("crates/xtask/src/gate/shown.rs"),
        Some(&Carried::AsProductFile),
        "{reach:?}"
    );
    let sandbox = format!("crates/xtask/{}/", "tests");
    let shot: Vec<&String> = reach.keys().filter(|f| f.starts_with(&sandbox)).collect();
    assert!(shot.is_empty(), "{shot:?}");
    let hook = format!("{}/{}", ".githooks", "reference-transaction");
    let support = format!("crates/xtask/{}/gate/support.rs", "tests");
    assert!(g.reach(std::slice::from_ref(&hook)).contains_key(&support));
    // The suite's key names the runner it shoots and the hook it
    // copies, and no product path: the product is what it lays out.
    let suite: Vec<String> = g
        .modules
        .keys()
        .filter(|f| f.starts_with(&sandbox))
        .cloned()
        .collect();
    assert!(!suite.is_empty());
    let inputs = g.inputs(&suite);
    let runner = format!("crates/xtask/{}/main.rs", "src");
    for named in [&hook, &runner] {
        assert!(inputs.contains(named), "{named}: {inputs:?}");
    }
    let product: Vec<&String> = inputs.iter().filter(|f| is_product(f)).collect();
    assert!(product.is_empty(), "{product:?}");
}

/// On a system that does not compile a module, the module is not in the
/// reach and hands its code readers nothing; a reader of it as it
/// stands is still handed it.
#[test]
fn a_module_another_system_alone_compiles_reaches_no_code_here() {
    let api = "crates/probe/src/api.rs".to_string();
    let win32 = "crates/probe/src/win32.rs".to_string();
    let model = "crates/probe/src/model.rs".to_string();
    let lister = "crates/probe/src/lister.rs".to_string();
    let mut g = drawn(&[(&api, &win32), (&model, &api)], &[(&lister, &win32)], &[]);
    g.only_on.insert(win32.clone(), vec!["windows".to_string()]);
    let changed = std::slice::from_ref(&win32);
    let on_windows = g.reach_on(changed, "windows");
    for owed in [&win32, &api, &model, &lister] {
        assert!(on_windows.contains_key(owed), "{owed}: {on_windows:?}");
    }
    let on_linux = g.reach_on(changed, "linux");
    assert_eq!(
        on_linux.into_iter().collect::<Vec<_>>(),
        vec![(lister.clone(), Carried::AsData)]
    );
    // A change compiled everywhere reaches the module's readers there.
    assert!(
        g.reach_on(std::slice::from_ref(&api), "linux")
            .contains_key(&model)
    );
}
