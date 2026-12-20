use super::super::files::rel;
use super::super::{Carried, build};

/// Without this edge, a change to a binary, or to anything only it
/// reads, selects none of the tests that run it.
#[test]
fn a_test_that_shoots_a_binary_reads_the_binary() {
    let root = crate::tree::workspace_root();
    let g = build(&root).expect("the graph of this tree");
    // Spelled in pieces: whole paths here would be read as this very
    // file reading each of them.
    let pairs = [
        ("xtask/tests/gate", "support.rs", "xtask/src", "main.rs"),
        (
            "platitude-core/tests/it/support",
            "integrate.rs",
            "platitude-core/src/bin",
            "pgg-todo-editor.rs",
        ),
    ];
    for (test_dir, test_name, bin_dir, bin_name) in pairs {
        let test = format!("crates/{test_dir}/{test_name}");
        let bin = format!("crates/{bin_dir}/{bin_name}");
        assert!(
            g.deps.get(&test).is_some_and(|reads| reads.contains(&bin)),
            "{test} shoots {bin} and the graph does not know it"
        );
    }
}

/// The gate's own reading (`complaints`), against a graph read fresh
/// off the sources.
#[test]
fn the_crate_roots_have_no_readers_and_every_path_resolves() {
    let root = crate::tree::workspace_root();
    let g = build(&root).expect("the graph of this tree");
    assert_eq!(super::super::complaints(&g), Vec::<String>::new());
    // A file two crates declare by `#[path]` is one node (`lexical`).
    let doubled: Vec<&String> = g.modules.keys().filter(|f| f.contains("/../")).collect();
    assert!(doubled.is_empty(), "{doubled:?}");
}

/// CI's files are CI's alone: nothing a gate runs reads one, so an edit
/// there reaches no file but itself. Qt's version, which the workflow
/// once carried, is a file of its own (`qt::PIN`).
#[test]
fn nothing_reads_a_file_of_cis() {
    let root = crate::tree::workspace_root();
    let g = build(&root).expect("the graph of this tree");
    // In pieces: whole, the name would be this file reading all of it.
    let ci = format!(".{}", "github");
    let mut files = Vec::new();
    let mut dirs = vec![root.join(&ci)];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).expect("a directory of CI's") {
            let path = entry.expect("an entry of it").path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                files.push(rel(&root, &path));
            }
        }
    }
    // The workflow older commits pin Qt in is spelled as it stands here.
    assert!(files.contains(&crate::qt::former_pin()), "{files:?}");
    for file in files {
        let reach = g.reach(std::slice::from_ref(&file));
        assert_eq!(reach.keys().collect::<Vec<_>>(), [&file]);
    }
}

/// Two paths the tree as it stands has into the verify harness, neither
/// of them through code the harness is built from: the container's
/// recipe, read by its driver; and the runner's own entry, which the
/// gate suite shoots and whose text the yard's test reads. Both owe the
/// tests of what they reach and no step a change to the harness's code
/// owes (`plan::steps` selects the verbs by `Whole`).
#[test]
fn a_file_read_as_it_stands_hands_the_harness_data_alone() {
    let root = crate::tree::workspace_root();
    let g = build(&root).expect("the graph of this tree");
    // In pieces: whole, each name would be this file reading it.
    let harness = ["verify", "demo"].map(|part| format!("crates/{}/src/{part}/", "xtask"));
    for changed in [
        format!("ci/{}/Dockerfile", "linux"),
        format!("crates/{}/src/structure/run.rs", "xtask"),
    ] {
        let reach = g.reach(std::slice::from_ref(&changed));
        let in_harness: Vec<(&String, &Carried)> = reach
            .iter()
            .filter(|(file, _)| harness.iter().any(|dir| file.starts_with(dir)))
            .collect();
        assert!(!in_harness.is_empty(), "{changed}: {reach:?}");
        assert!(
            in_harness
                .iter()
                .all(|(_, carried)| **carried < Carried::Whole),
            "{changed} reaches the harness as code: {in_harness:?}"
        );
    }
}

#[test]
fn agent_control_changes_do_not_change_the_app_driver() {
    let g = build(&crate::tree::workspace_root()).expect("the graph of this tree");
    let src = format!("crates/{}/src", "xtask");
    let drivers = ["verify", "demo"].map(|part| format!("{src}/{part}/"));
    for relative in ["hook/codex.rs", "hook/codex_land.rs", "hook/language.rs"] {
        let changed = format!("{src}/{relative}");
        let reach = g.reach(std::slice::from_ref(&changed));
        let leaked: Vec<_> = reach
            .iter()
            .filter(|(file, carried)| {
                **carried == Carried::Whole && drivers.iter().any(|dir| file.starts_with(dir))
            })
            .map(|(file, _)| (file, g.why(std::slice::from_ref(&changed), file)))
            .collect();
        assert!(
            leaked.is_empty(),
            "{changed} changes the app driver: {:?}",
            leaked.first()
        );
        assert!(
            reach
                .iter()
                .any(|(file, _)| { g.modules.get(file).is_some_and(|module| module.has_tests) }),
            "the control's tests are still owed: {changed}"
        );
    }
}

/// A file two trees declare under two conditions is compiled wherever
/// either holds, which the graph reads as everywhere.
#[test]
fn a_file_two_trees_declare_apart_is_compiled_wherever_either_does() {
    let tree = crate::yard::Yard::new("graph-cfg");
    let write = |file: &str, text: &str| {
        let path = tree.join(file);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("the directory");
        std::fs::write(path, text).expect("the file");
    };
    write(
        "crates/probe/src/main.rs",
        "#[cfg(windows)]\n#[path = \"shared.rs\"]\nmod near;\nfn main() {}\n",
    );
    write(
        "crates/probe/src/bin/other.rs",
        "#[cfg(unix)]\n#[path = \"../shared.rs\"]\nmod far;\nfn main() {}\n",
    );
    write("crates/probe/src/shared.rs", "pub fn shared() {}\n");
    let g = build(&tree).expect("the graph of the probe tree");
    for os in ["windows", "linux"] {
        assert!(g.compiled_on("crates/probe/src/shared.rs", os), "{os}");
    }
}

/// The app's window frame is declared for Windows alone, and with it every
/// module under it; a model beside it is compiled everywhere.
#[test]
fn the_window_frame_is_compiled_on_windows_alone() {
    let root = crate::tree::workspace_root();
    let g = build(&root).expect("the graph of this tree");
    // In pieces: whole, each name would be this file reading it.
    let app = format!("crates/{}", "platitude-app");
    let window = format!("{app}/src/winframe/win32/{}", "frame.rs");
    assert!(g.compiled_on(&window, "windows"));
    assert!(!g.compiled_on(&window, "linux"));
    let model = format!("{app}/src/models/{}", "facts.rs");
    assert!(g.compiled_on(&model, "linux"));
}

/// A module reads its package's manifest and build script, and the
/// script reads what it hands the linker.
#[test]
fn a_crate_is_built_from_its_manifest_and_script() {
    let root = crate::tree::workspace_root();
    let g = build(&root).expect("the graph of this tree");
    // In pieces: whole, each name would be this file reading it.
    let app = format!("crates/{}", "platitude-app");
    let script = format!("{app}/{}", "build.rs");
    let model = format!("{app}/src/models/{}", "facts.rs");
    for read in [format!("{app}/{}", "Cargo.toml"), script.clone()] {
        assert!(
            g.deps
                .get(&model)
                .is_some_and(|reads| reads.contains(&read)),
            "{model} is compiled as {read} says"
        );
    }
    let resource = format!("{app}/assets/{}", "platitude.res");
    assert!(
        g.deps
            .get(&script)
            .is_some_and(|reads| reads.contains(&resource)),
        "{script} hands the linker {resource}"
    );
}

/// Taken out, a file has no edge left: what still names it is found by
/// its strings — the resource the app's build script links, the hook the
/// gate embeds and the directory node that held it.
#[test]
fn what_names_a_file_taken_out_is_read_off_its_strings() {
    let root = crate::tree::workspace_root();
    let g = build(&root).expect("the graph of this tree");
    // In pieces: whole, each name would be this file reading it.
    let app = format!("crates/{}", "platitude-app");
    let cases = [
        (
            format!("{app}/assets/{}", "platitude.res"),
            vec![format!("{app}/{}", "build.rs")],
        ),
        (
            format!("{}/{}", ".githooks", "reference-transaction"),
            vec![
                format!("{}/", ".githooks"),
                format!("crates/xtask/src/gate/{}", "hooks.rs"),
            ],
        ),
    ];
    for (gone, readers) in cases {
        let named = g.naming(&root, &[gone.clone()].into());
        for reader in readers {
            assert!(named.contains(&reader), "{gone}: {named:?}");
        }
    }
}

/// A C++ header a bridge includes is read by its crate's build script,
/// which builds it: a change to the header alone reaches the crate.
#[test]
fn every_header_a_crate_holds_reaches_its_build_script() {
    let root = crate::tree::workspace_root();
    let g = build(&root).expect("the graph of this tree");
    let crates = root.join("crates");
    let mut headers = Vec::new();
    let mut dirs = vec![crates.clone()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir)
            .expect("a directory of the tree")
            .flatten()
        {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() && name != "target" {
                dirs.push(path);
            } else if name.ends_with(".h") {
                headers.push(path);
            }
        }
    }
    assert!(!headers.is_empty(), "the bridges' headers");
    for header in headers {
        let named = header
            .trim_prefix(&root)
            .to_string_lossy()
            .replace('\\', "/");
        let package: String = named.split('/').take(2).collect::<Vec<_>>().join("/");
        let script = format!("{package}/build.rs");
        let reach = g.reach(std::slice::from_ref(&named));
        assert!(
            reach.contains_key(&script),
            "{named} reaches no {script}: {reach:?}"
        );
    }
}

/// The gate reads the product and a landing runs the gate, so a product
/// change enters `land` at `land/run.rs`, and ends there but for the facade
/// naming it. What the line of landings, the seats, the pictures and the
/// rigs stand on reads neither the gate nor that landing: one read of
/// either from in there, and a change to the product alone owes nearly
/// every test the tool has. The container's side and the sweep it runs in
/// there stand apart from the product too.
#[test]
fn a_product_change_stops_at_the_landing_that_runs_the_gate() {
    let g = build(&crate::tree::workspace_root()).expect("the graph of this tree");
    // In pieces: whole, each name would be this file reading it.
    let sources = ["platitude-core", "platitude-app"].map(|name| format!("crates/{name}/src/"));
    let changed: Vec<String> = g
        .deps
        .keys()
        .filter(|file| sources.iter().any(|dir| file.starts_with(dir)))
        .cloned()
        .collect();
    assert!(!changed.is_empty(), "no source of the product in the graph");
    let src = format!("crates/{}/src", "xtask");
    let apart = [
        "budget", "demo", "land", "linux", "perf", "seats", "shots", "sweep",
    ];
    let reached: Vec<String> = g
        .reach(&changed)
        .into_keys()
        .filter(|file| {
            apart
                .iter()
                .any(|part| file.starts_with(&format!("{src}/{part}/")))
        })
        .collect();
    let meant = ["mod.rs", "run.rs"].map(|name| format!("{src}/land/{name}"));
    let why = reached
        .iter()
        .find(|file| !meant.contains(file))
        .and_then(|file| g.why(&changed, file));
    assert_eq!(reached, meant, "{why:?}");
}
