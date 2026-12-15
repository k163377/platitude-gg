use super::copy_module;
use crate::yard::Yard;

/// The product's modules of singletons stand in directories under `ui/`,
/// and the import path finds each where its URI says: the staging keeps
/// them as they stand, and takes nothing a module does not read.
#[test]
fn the_staging_keeps_the_modules_under_the_product_s_as_they_stand() {
    let root = Yard::new("qmltest-modules");
    let ui = root.join("ui");
    std::fs::create_dir_all(ui.join("words")).expect("the fixture's dirs");
    for (path, text) in [
        ("qmldir", "module platitude.ui\n"),
        ("Part.qml", "Item {}\n"),
        ("notes.md", "not QML\n"),
        ("words/qmldir", "module platitude.ui.words\n"),
        ("words/Words.qml", "QtObject {}\n"),
    ] {
        std::fs::write(ui.join(path), text).expect("the fixture");
    }
    let staged = root.join("import/platitude/ui");
    copy_module(&ui, &staged).expect("stage the module");
    for path in ["qmldir", "Part.qml", "words/qmldir", "words/Words.qml"] {
        assert!(staged.join(path).is_file(), "{path}");
    }
    assert!(!staged.join("notes.md").exists());
}
