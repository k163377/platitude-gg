use super::{
    Came, FAILED, KEPT, LITTER_AGE, MANIFEST, Manifest, Ran, Setup, TESTS, beyond_the_newest,
    environment, failed_root, in_the_files_order, keep, litter, manifest, reported_paths, sweep,
};
use crate::yard::Yard;
use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

/// A red run's staging directory goes under [`FAILED`] whole, its log
/// beside a manifest that says how its runner ended and, in whatever bytes
/// the log holds, what it says of the file; of the kept runs, the sweep
/// leaves the newest.
#[test]
fn a_red_run_is_kept_with_its_manifest_and_only_the_newest_stand() {
    let root = Yard::new("qmltest-kept");
    let work = "target/qmltest/4242";
    let staged = root.join(work);
    std::fs::create_dir_all(staged.join("import").join("platitude")).expect("a staged tree");
    let log = b"Config: Using QtTest library 6.12.0\n\
                FAIL!  : qmltestrunner::tst_x::compile() Cannot install element 'X\xe9'\n";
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
    assert_eq!(std::fs::read(dir.join("tst_x.txt")).expect("the log"), log);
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
