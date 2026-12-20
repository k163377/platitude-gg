use super::{copy_module, declared};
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

/// A stand-in is declared as what its file makes it: a singleton, or a type
/// a test stands.
#[test]
fn a_stand_in_is_declared_as_its_file_says() {
    assert_eq!(
        declared("Facts.qml", "pragma Singleton\n\nQtObject {}\n"),
        "singleton Facts 1.0 Facts.qml\n"
    );
    assert_eq!(
        declared("Tab.qml", "import QtQuick\n\nQtObject {}\n"),
        "Tab 1.0 Tab.qml\n"
    );
}
