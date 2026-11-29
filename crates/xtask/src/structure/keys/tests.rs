use super::judge::{READ, findings, judge};
use super::read::{File, Tree, key_literal};

/// Each failing line, as `<file>:<line>`, of a tree of these files.
fn failing(files: &[(String, &str)]) -> Vec<String> {
    let read: Vec<File> = files
        .iter()
        .map(|(name, text)| File::of(name, text))
        .collect();
    let tree = Tree::of(&read);
    read.iter()
        .flat_map(|file| {
            judge(file, &tree)
                .into_iter()
                .map(|finding| format!("{}:{}", file.shown, finding.line))
        })
        .collect()
}

const UI: &str = "crates/platitude-app/src/ui/";

fn ui(name: &str) -> String {
    format!("{UI}{name}")
}

/// A button base keeping its contract.
const BUTTON: &str = "ToolButton {\n    id: b\n    property string words: \"\"\n    \
                      property string accessKey: \"\"\n    readonly property string liveKey: b.enabled ? \
                      b.accessKey : \"\"\n    text: Words.keyMark(b.liveKey)\n    Accessible.name: b.words\n    \
                      contentItem: PlainTextLabel {\n        text: b.words\n    }\n}\n";

/// A label the app's parts are rooted in: the text of its own.
const LABEL: &str =
    "T.Label {\n    id: l\n    Timer {\n        onTriggered: l.text = row.name\n    }\n}\n";

#[test]
fn a_state_or_an_action_writes_qt_words_and_keys_too() {
    // `PropertyChanges` in both of Qt 6's spellings, a `PropertyAction`, a `Binding`; a label's own words pass,
    // and a target no id names is counted as a control.
    let pane = "Item {\n    HoverToolButton { id: go }\n    Label { id: note }\n    states: [\n        State {\n            \
                PropertyChanges { go.accessKey: row.name.charAt(0) }\n            \
                PropertyChanges { go.text: row.name }\n            \
                PropertyChanges { target: go; text: row.name; accessKey: \"G\" }\n            \
                PropertyChanges { note.text: row.name; go.accessKey: \"G\" }\n            \
                PropertyChanges { target: go; accessKey: row.key }\n        }\n    ]\n    \
                PropertyAction { target: go; property: \"text\"; value: row.name }\n    \
                PropertyAction { target: go; property: \"accessKey\"; value: row.key }\n    \
                PropertyAction { target: go; property: \"accessKey\"; value: \"G\" }\n    \
                PropertyAction { target: note; property: \"text\"; value: row.name }\n    \
                Binding { target: go; property: \"accessKey\"; value: row.key }\n    \
                PropertyAction { targets: [note, go]; properties: \"opacity,text\"; value: row.name }\n    \
                PropertyAction { target: root.button; property: \"text\"; value: row.name }\n}\n";
    assert_eq!(
        failing(&[(ui("HoverToolButton.qml"), BUTTON), (ui("Pane.qml"), pane)]),
        [
            ui("Pane.qml:6"),
            ui("Pane.qml:7"),
            ui("Pane.qml:8"),
            ui("Pane.qml:10"),
            ui("Pane.qml:13"),
            ui("Pane.qml:14"),
            ui("Pane.qml:17"),
            ui("Pane.qml:18"),
            ui("Pane.qml:19")
        ]
    );
}

#[test]
fn a_value_source_writes_what_it_is_on() {
    // A `Behavior` with no animation naming a value writes nothing of its own.
    let pane = "Item {\n    HoverToolButton {\n        Binding on text {\n            value: row.name\n        }\n        \
                Behavior on text {\n            PropertyAnimation {}\n        }\n        \
                Binding on accessKey { value: row.key }\n        Binding on accessKey { value: \"H\" }\n    }\n    \
                Label {\n        Binding on text { value: row.name }\n    }\n}\n";
    assert_eq!(
        failing(&[(ui("HoverToolButton.qml"), BUTTON), (ui("Pane.qml"), pane)]),
        [ui("Pane.qml:3"), ui("Pane.qml:9")]
    );
}

#[test]
fn a_script_writing_a_controls_own_words_or_a_key_is_found() {
    // Unqualified, a name is the object's the script is written in: a button's words, a label's own text; where
    // the object holds none, QML looks it up further out, so the write names its object by id. Script's own
    // names — declared, a parameter — are no property.
    let button = "ToolButton {\n    id: b\n    onClicked: text = row.name\n    Timer {\n        \
                  onTriggered: accessKey = row.key\n        onRunningChanged: text = row.name\n    }\n    \
                  PlainTextLabel {\n        Component.onCompleted: text = row.name\n    }\n}\n";
    let local = "ToolButton {\n    onClicked: {\n        let text = row.name\n        text += \"!\"\n    }\n    \
                 function go(title, text) {\n        text = title\n    }\n    onReleased: {\n        \
                 if (enabled) {\n            text = row.name\n        }\n    }\n}\n";
    assert_eq!(
        failing(&[
            (ui("PlainTextLabel.qml"), LABEL),
            (ui("Bare.qml"), button),
            (ui("Local.qml"), local)
        ]),
        [
            ui("Bare.qml:3"),
            ui("Bare.qml:5"),
            ui("Bare.qml:6"),
            ui("Local.qml:11")
        ]
    );
}

#[test]
fn a_map_is_judged_by_what_its_component_makes() {
    // A label's words pass; a component no id names, a loader and QML in a string are counted as controls. A
    // comment or a string in the map is no key of it.
    let pane = "Item {\n    id: pane\n    Component {\n        id: labelMaker\n        PlainTextLabel {}\n    }\n    \
                Component {\n        id: rowMaker\n        AppMenuItem {}\n    }\n    function go(text) {\n        \
                labelMaker.createObject(pane, { text: name })\n        \
                rowMaker.createObject(pane, { \"text\": name })\n        \
                held.createObject(pane, { text: name })\n        \
                rowMaker.createObject(pane, {\n            // its text: the row's\n            \
                \"words\": \"title: x\", text\n        })\n        \
                loader.setSource(\"Row.qml\", { \"title\": name })\n        \
                Qt.createQmlObject(\"import QtQuick.Controls; Button { text: name }\", pane)\n    }\n}\n";
    let row = "MenuItem {\n    id: r\n}\n";
    assert_eq!(
        failing(&[
            (ui("PlainTextLabel.qml"), LABEL),
            (ui("AppMenuItem.qml"), row),
            (ui("Pane.qml"), pane)
        ]),
        [
            ui("Pane.qml:13"),
            ui("Pane.qml:14"),
            ui("Pane.qml:17"),
            ui("Pane.qml:19"),
            ui("Pane.qml:20")
        ]
    );
}

#[test]
fn a_model_filling_a_controls_words_or_key_is_found() {
    let pane = "Item {\n    ListView {\n        delegate: ItemDelegate {\n            required text\n        }\n    }\n    \
                Repeater {\n        AppMenuItem {\n            required property string words\n            \
                required accessKey\n        }\n    }\n    ListView {\n        delegate: Label {\n            \
                required text\n        }\n    }\n}\n";
    assert_eq!(
        failing(&[(ui("Pane.qml"), pane)]),
        [ui("Pane.qml:4"), ui("Pane.qml:10")]
    );
}

#[test]
fn one_object_opens_on_a_line() {
    // A block of script on the line is no object, and groups on it are read; what stands before an object, or
    // after the one it closes, is not.
    let pane = "Item {\n    AppMenu { AppMenuItem { words: row.name } }\n    \
                Behavior on opacity { NumberAnimation {} }\n    \
                AppMenuItem { words: row.name; onTriggered: { go() } }\n    \
                PropertyChanges { go { opacity: 1 } }\n    \
                font { bold: true } anchors { fill: parent }\n    \
                opacity: 1; contentItem: Label {\n    }\n    Item {} Item {}\n}\n";
    assert_eq!(
        failing(&[(ui("Pane.qml"), pane)]),
        [
            ui("Pane.qml:2"),
            ui("Pane.qml:3"),
            ui("Pane.qml:7"),
            ui("Pane.qml:9")
        ]
    );
}

#[test]
fn a_group_written_as_a_block_binds_its_names() {
    // Open over lines, closed on one, or left open on an object's own line; a palette's `text` is a colour.
    let pane = "Item {\n    HoverToolButton { id: go }\n    Label { id: note }\n    states: [\n        State {\n            \
                PropertyChanges {\n                go { text: row.name }\n                \
                note { text: row.name }\n            }\n            PropertyChanges {\n                go {\n                    \
                accessKey: row.key\n                }\n            }\n            \
                PropertyChanges { go { accessKey: \"G\" } }\n        }\n    ]\n    \
                font { family: row.name; bold: true }\n    palette.text: row.colour\n    \
                PropertyChanges { go {\n        text: row.name\n    } }\n}\n";
    assert_eq!(
        failing(&[(ui("HoverToolButton.qml"), BUTTON), (ui("Pane.qml"), pane)]),
        [ui("Pane.qml:7"), ui("Pane.qml:12"), ui("Pane.qml:21")]
    );
}

#[test]
fn every_member_of_a_line_is_read() {
    let pane = "Item {\n    HoverToolButton { id: go; words: row.name }\n    Label { id: note; text: row.name }\n    \
                PropertyChanges { note.text: row.name; go.text: row.name }\n    HoverToolButton {\n        \
                id: other; text: row.name\n    }\n    PropertyChanges { target: other; words: row.name }\n}\n";
    assert_eq!(
        failing(&[(ui("HoverToolButton.qml"), BUTTON), (ui("Pane.qml"), pane)]),
        [ui("Pane.qml:4"), ui("Pane.qml:6")]
    );
}

#[test]
fn a_dotted_name_no_id_names_is_counted_as_a_control() {
    // An attached property is no object of the file's.
    let pane = "Item {\n    PropertyChanges { button.text: row.name }\n    \
                PropertyChanges { note.title: row.name }\n    Item { ToolTip.text: row.name }\n    \
                Label { id: note }\n    HoverToolButton { action.text: row.name }\n}\n";
    assert_eq!(
        failing(&[(ui("HoverToolButton.qml"), BUTTON), (ui("Pane.qml"), pane)]),
        [ui("Pane.qml:2"), ui("Pane.qml:6")]
    );
}

#[test]
fn an_alias_keeps_a_keys_name_and_no_controls_words() {
    let pane = "Item {\n    HoverToolButton { id: go }\n    Label { id: note }\n    \
                property alias key: go.accessKey\n    property alias accessKey: go.accessKey\n    \
                property alias label: go.text\n    property alias shown: note.text\n}\n";
    assert_eq!(
        failing(&[(ui("HoverToolButton.qml"), BUTTON), (ui("Pane.qml"), pane)]),
        [ui("Pane.qml:4"), ui("Pane.qml:6")]
    );
}

#[test]
fn the_key_qt_is_handed_is_read_only_and_the_bases_own() {
    // Over two lines too; a key declared with no value is none.
    let base = |live: &str| {
        format!(
            "ToolButton {{\n    id: b\n    property string words: \"\"\n    property string accessKey\n    \
             {live}\n    text: Words.keyMark(b.liveKey)\n    Accessible.name: b.words\n    contentItem: Item {{}}\n}}\n"
        )
    };
    let loose = base("property string liveKey: b.accessKey");
    let made = base(
        "readonly property string liveKey: b.enabled ? b.words.charAt(0)\n                                      : \"\"",
    );
    let held = base(
        "readonly property string liveKey: b.enabled && !b.checkable\n                                      ? b.accessKey : \"\"",
    );
    assert_eq!(
        failing(&[
            (ui("Loose.qml"), loose.as_str()),
            (ui("Made.qml"), made.as_str()),
            (ui("Held.qml"), held.as_str())
        ]),
        [ui("Loose.qml:5"), ui("Made.qml:5")]
    );
}

#[test]
fn a_key_no_value_or_a_model_fills() {
    let pane = "Item {\n    AppMenuItem {\n        property string accessKey\n    }\n    AppMenuItem {\n        \
                required property string accessKey\n    }\n}\n";
    assert_eq!(failing(&[(ui("Pane.qml"), pane)]), [ui("Pane.qml:6")]);
}

#[test]
fn a_controls_own_words_read_unqualified_are_found() {
    // A label's own text, script's own names, what a value source is on and a signal's parameter are no read of
    // the control's; the harness and the tests alike, a test reads it.
    let pane = "Item {\n    HoverToolButton {\n        onClicked: log(text)\n        Accessible.description: text\n        \
                Label {\n            text: text + \"!\"\n        }\n        Timer {\n            \
                onTriggered: log(text)\n        }\n        function go(text) { log(text) }\n        onPressed: {\n            \
                let text = row.name\n            log(text)\n        }\n        Behavior on text {\n            \
                enabled: true\n        }\n        signal picked(string text)\n    }\n    Menu {\n        \
                onOpened: log(title)\n    }\n}\n";
    let test = "crates/platitude-app/tests/qml/tst_pane.qml";
    assert_eq!(
        failing(&[
            (ui("HoverToolButton.qml"), BUTTON),
            (ui("Pane.qml"), pane),
            (test.to_string(), pane)
        ]),
        [
            ui("Pane.qml:3"),
            ui("Pane.qml:4"),
            ui("Pane.qml:9"),
            ui("Pane.qml:22")
        ]
    );
}

#[test]
fn an_arrows_parameter_and_an_id_are_no_controls_words() {
    // QML looks an id up before the object's properties; an arrow's expression ends at a `,` of its own level.
    let button = "HoverToolButton {\n    onCopyRequested: text => clipboard.copy(text)\n    \
                  onNamed: text => list.naming = text\n    onPicked: (title, text) => log(title + text)\n    \
                  onHeld: log(text)\n    Label {\n        id: title\n        y: title.height\n    }\n    \
                  onMoved: f(row => row.text, text)\n}\n";
    assert_eq!(
        failing(&[
            (ui("HoverToolButton.qml"), BUTTON),
            (ui("Copy.qml"), button)
        ]),
        [ui("Copy.qml:5"), ui("Copy.qml:10")]
    );
}

#[test]
fn a_behavior_writes_what_its_animation_names() {
    let pane = "Item {\n    HoverToolButton {\n        Behavior on text {\n            PropertyAnimation {\n                \
                to: row.name\n            }\n        }\n        Behavior on accessKey {\n            \
                PropertyAction {\n                value: row.key\n            }\n        }\n        \
                Behavior on accessKey {\n            PropertyAction {\n                value: \"K\"\n            }\n        \
                }\n    }\n    Label {\n        Behavior on text {\n            PropertyAnimation {\n                \
                to: row.name\n            }\n        }\n    }\n}\n";
    assert_eq!(
        failing(&[(ui("HoverToolButton.qml"), BUTTON), (ui("Pane.qml"), pane)]),
        [ui("Pane.qml:5"), ui("Pane.qml:10")]
    );
}

#[test]
fn an_aligned_assignment_is_a_write() {
    let button = "ToolButton {\n    onClicked: {\n        text                          = row.name\n    }\n}\n";
    assert_eq!(
        failing(&[(ui("Aligned.qml"), button)]),
        [ui("Aligned.qml:3")]
    );
}

#[test]
fn a_character_of_more_than_one_byte_is_read_whole() {
    let pane = "Item {\n    HoverToolButton { id: go }\n    Label {\n        text: «go.text»\n    }\n    ×Item {\n    \
                }\n}\n";
    assert_eq!(
        failing(&[(ui("HoverToolButton.qml"), BUTTON), (ui("Pane.qml"), pane)]),
        [ui("Pane.qml:4")]
    );
}

#[test]
fn a_parameter_or_a_name_the_object_holds_is_no_controls() {
    // A default, an arrow's, a catch's and a loop's own name; a name an object declares or its type's root does.
    let button = "ToolButton {\n    function go(text = \"x\") { text = row.name }\n    \
                  onClicked: (text) => { text = row.name }\n    onPressed: text => { text = row.name }\n    \
                  onReleased: {\n        try { go() } catch (text) { text = row.name }\n        \
                  for (const title of rows) { log(title) }\n    }\n    Item {\n        property string text: \"\"\n        \
                  onVisibleChanged: text = row.name\n    }\n    Field {\n        onVisibleChanged: text = row.name\n    \
                  }\n    onToggled: log(text)\n}\n";
    let field = "Item {\n    property string text: \"\"\n}\n";
    assert_eq!(
        failing(&[(ui("Field.qml"), field), (ui("Script.qml"), button)]),
        [ui("Script.qml:16")]
    );
}

#[test]
fn a_control_that_toggles_takes_no_key() {
    // Qt's own or a button made checkable; a menu's row toggles as its letter is pressed.
    let check = "CheckBox {\n    id: c\n    property string words: \"\"\n    text: \"\"\n    \
                 Accessible.name: c.words\n    contentItem: Item {}\n}\n";
    let keyed = "CheckBox {\n    id: k\n    property string words: \"\"\n    property string accessKey: \"\"\n    \
                 readonly property string liveKey: k.accessKey\n    text: \"\"\n    Accessible.name: k.words\n    \
                 contentItem: Item {}\n}\n";
    let marked = "CheckBox {\n    id: m\n    property string words: \"\"\n    text: Words.keyMark(m.words)\n    \
                  Accessible.name: m.words\n    contentItem: Item {}\n}\n";
    let row = "MenuItem {\n    id: r\n}\n";
    let pane = "Item {\n    AppCheckBox { words: row.name; accessKey: \"K\" }\n    \
                HoverToolButton { checkable: true; accessKey: \"E\" }\n    \
                HoverToolButton { checkable: false; accessKey: \"F\" }\n    \
                HoverToolButton { checkable: row.shown; accessKey: \"\" }\n    \
                AppMenuItem { checkable: true; accessKey: \"M\" }\n    Switch { text: \"\" }\n}\n";
    assert_eq!(
        failing(&[
            (ui("AppCheckBox.qml"), check),
            (ui("KeyedBox.qml"), keyed),
            (ui("MarkedBox.qml"), marked),
            (ui("AppMenuItem.qml"), row),
            (ui("HoverToolButton.qml"), BUTTON),
            (ui("Pane.qml"), pane)
        ]),
        [
            ui("KeyedBox.qml:4"),
            ui("KeyedBox.qml:5"),
            ui("MarkedBox.qml:4"),
            ui("Pane.qml:2"),
            ui("Pane.qml:3"),
            ui("Pane.qml:7")
        ]
    );
}

#[test]
fn the_hook_reads_one_file_against_the_tree_on_disk() {
    let root = crate::yard::Yard::new("keys-hook");
    for dir in READ {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    std::fs::write(root.join(UI).join("HoverToolButton.qml"), BUTTON).unwrap();
    let pane = "Item {\n    HoverToolButton {\n        text: row.name\n    }\n}\n";
    let inside: Vec<usize> = findings(&root, &ui("Pane.qml"), pane)
        .iter()
        .map(|finding| finding.line)
        .collect();
    let outside = findings(&root, "crates/platitude-app/src/models/Pane.qml", pane);
    assert_eq!(inside, [3]);
    assert!(outside.is_empty());
}

/// A file of these lines.
fn lines(of: &[&str]) -> String {
    of.join("\n") + "\n"
}

#[test]
fn a_line_read_in_part_is_counted() {
    // An object's brace on a line of its own (3, and the root's at Root.qml:2); a member after the brace that
    // closes a group (9), an object (12) or a block (15); a value's next line going on with a member (17). Script's
    // own `} else {`, an expression going on past the brace it closes and a list's elements are read as they are.
    let pane = lines(&[
        "Item {",
        "    HoverToolButton",
        "    {",
        "        accessKey: row.key",
        "    }",
        "    HoverToolButton {",
        "        font {",
        "            bold: true",
        "        } accessKey: row.key",
        "        contentItem: Label {",
        "            text: \"x\"",
        "        } accessKey: row.key",
        "        onClicked: {",
        "            go()",
        "        } accessKey: row.key",
        "        words: cond",
        "            ? \"a\" : \"b\"; accessKey: row.key",
        "    }",
        "    HoverToolButton {",
        "        onClicked: if (x) {",
        "            go()",
        "        } else {",
        "            stop()",
        "        }",
        "        width: ({",
        "            a: 1",
        "        }).a",
        "        model: [",
        "            { name: \"a\" },",
        "            { name: \"b\" }",
        "        ]",
        "    }",
        "}",
    ]);
    let root = lines(&[
        "Item",
        "{",
        "    HoverToolButton {",
        "        words: row.name",
        "    }",
        "}",
    ]);
    assert_eq!(
        failing(&[
            (ui("HoverToolButton.qml"), BUTTON),
            (ui("Pane.qml"), &pane),
            (ui("Root.qml"), &root)
        ]),
        [
            ui("Pane.qml:3"),
            ui("Pane.qml:9"),
            ui("Pane.qml:12"),
            ui("Pane.qml:15"),
            ui("Pane.qml:17"),
            ui("Root.qml:2")
        ]
    );
}

#[test]
fn a_name_spelled_in_a_string_or_beside_an_alias_is_read_as_written_out() {
    // `go["text"]` is `go.text`; a line declaring an alias goes on being read past it; a template literal's
    // `${…}` is no code this check reads, so the product and the harness build words otherwise.
    let pane = lines(&[
        "Item {",
        "    HoverToolButton { id: go }",
        "    Label { id: note }",
        "    property alias goWords: go.words; Component.onCompleted: go.text = row.name",
        "    function rename() {",
        "        go[\"text\"] = row.name",
        "        go['accessKey'] = row.key",
        "        note[\"text\"] = row.name",
        "        return go[\"text\"] + note['text']",
        "    }",
        "    readonly property string said: `${go.words}`",
        "}",
    ]);
    let test = "crates/platitude-app/tests/qml/tst_pane.qml";
    assert_eq!(
        failing(&[
            (ui("HoverToolButton.qml"), BUTTON),
            (ui("Pane.qml"), &pane),
            (test.to_string(), &pane)
        ]),
        [
            ui("Pane.qml:4"),
            ui("Pane.qml:6"),
            ui("Pane.qml:7"),
            ui("Pane.qml:9"),
            ui("Pane.qml:11"),
            format!("{test}:4"),
            format!("{test}:6"),
            format!("{test}:7")
        ]
    );
}

#[test]
fn a_control_is_made_and_written_only_as_the_check_reads_it() {
    // A map handed to the maker of a control is written in the call — in the product and the harness, where a
    // test's own is its fixture —, a writer names the property of a control it writes as a string, and an alias
    // named `accessKey` is one of a key. What the check cannot see to be a control stays a writer's own.
    let pane = lines(&[
        "Item {",
        "    id: pane",
        "    readonly property string which: \"text\"",
        "    HoverToolButton { id: go }",
        "    Label { id: note }",
        "    Component {",
        "        id: rowMaker",
        "        AppMenuItem {}",
        "    }",
        "    Component {",
        "        id: noteMaker",
        "        Label {}",
        "    }",
        "    function add(extra) {",
        "        const props = { words: row.name, accessKey: row.key }",
        "        rowMaker.createObject(pane, props)",
        "        rowMaker.createObject(pane, Object.assign({ words: row.name }, extra))",
        "        noteMaker.createObject(pane, props)",
        "        rowMaker.createObject(pane, { words: row.name, accessKey: \"R\" })",
        "        rowMaker.createObject(pane)",
        "    }",
        "    Binding { target: go; property: pane.which; value: row.name }",
        "    Binding { target: note; property: pane.which; value: row.name }",
        "    NumberAnimation { target: pane.view; property: pane.which }",
        "}",
    ]);
    let keyed = lines(&[
        "ToolButton {",
        "    id: b",
        "    property string words: \"\"",
        "    property alias accessKey: b.words",
        "    readonly property string liveKey: b.enabled ? b.accessKey : \"\"",
        "    text: Words.keyMark(b.liveKey)",
        "    Accessible.name: b.words",
        "    contentItem: PlainTextLabel {",
        "        text: b.words",
        "    }",
        "}",
    ]);
    let passed = lines(&[
        "Item {",
        "    property alias accessKey: go.accessKey",
        "    HoverToolButton { id: go }",
        "}",
    ]);
    let row = "MenuItem {\n    id: r\n}\n";
    let test = "crates/platitude-app/tests/qml/tst_pane.qml";
    assert_eq!(
        failing(&[
            (ui("HoverToolButton.qml"), BUTTON),
            (ui("AppMenuItem.qml"), row),
            (ui("Pane.qml"), &pane),
            (test.to_string(), &pane),
            (ui("KeyedButton.qml"), &keyed),
            (ui("Passed.qml"), &passed)
        ]),
        [
            ui("Pane.qml:16"),
            ui("Pane.qml:17"),
            ui("Pane.qml:22"),
            format!("{test}:22"),
            ui("KeyedButton.qml:4")
        ]
    );
}

#[test]
fn a_controls_qt_words_are_written_by_its_base_alone() {
    let pane = "Item {\n    HoverToolButton {\n        text: qsTr(\"Clear\")\n    }\n    HoverToolButton {\n        \
                words: row.name\n        accessKey: \"C\"\n    }\n    ToolButton {\n        text: qsTr(\"Bare\")\n    \
                }\n    Label {\n        text: row.name\n    }\n    HoverToolButton { words: row.name; text: \"x\" }\n}\n";
    assert_eq!(
        failing(&[(ui("HoverToolButton.qml"), BUTTON), (ui("Pane.qml"), pane)]),
        [ui("Pane.qml:3"), ui("Pane.qml:10"), ui("Pane.qml:15")]
    );
}

#[test]
fn an_inline_component_is_the_control_it_is_rooted_in() {
    let pane = "Item {\n    component Panel: HoverToolButton {\n        words: \"Search\"\n    }\n    Panel {\n        \
                text: qsTr(\"Go\")\n    }\n}\n";
    assert_eq!(
        failing(&[(ui("HoverToolButton.qml"), BUTTON), (ui("Pane.qml"), pane)]),
        [ui("Pane.qml:6")]
    );
}

#[test]
fn a_base_declares_its_words_and_key_and_draws_and_names_itself() {
    let bare = "ToolButton {\n    id: b\n    property string words: \"\"\n    readonly property string liveKey: \
                \"\"\n    text: Words.keyMark(b.liveKey)\n}\n";
    let menu = "Menu {\n    id: m\n    property string words\n    property string accessKey: \"\"\n    \
                readonly property string liveKey: m.accessKey\n    title: Words.keyMark(m.liveKey)\n}\n";
    let row = "MenuItem {\n    id: r\n    property string words: \"\"\n    property string accessKey: \"\"\n    \
               readonly property string liveKey: r.accessKey\n    text: Words.keyMark(r.liveKey)\n    \
               Accessible.name: r.words\n    contentItem: Item {}\n}\n";
    let card_row = row.replace(
        "text: Words.keyMark(r.liveKey)",
        "text: r.subMenu !== null ? r.subMenu.title\n                         : Words.keyMark(r.liveKey)",
    );
    let titled = "Menu {\n    id: m\n    title: m.words\n}\n";
    assert_eq!(
        failing(&[
            (ui("Bare.qml"), bare),
            (ui("Card.qml"), menu),
            (ui("Row.qml"), row),
            (ui("CardRow.qml"), card_row.as_str()),
            (ui("Titled.qml"), titled),
        ]),
        [
            ui("Bare.qml:1"),
            ui("Bare.qml:4"),
            ui("Row.qml:6"),
            ui("Titled.qml:3")
        ]
    );
}

#[test]
fn a_key_is_a_capital_or_a_digit_written_as_it_is() {
    let pane = "Item {\n    AppMenuItem {\n        accessKey: \"W\" // the witness\n    }\n    AppMenuItem {\n        \
                accessKey: row.key\n    }\n    AppMenuItem { accessKey: \"w\" }\n    AppMenuItem { words: \"x\"; \
                accessKey: \"7\" }\n    function go() {\n        row.accessKey = \"Q\"\n    }\n}\n";
    assert_eq!(
        failing(&[(ui("Pane.qml"), pane)]),
        [ui("Pane.qml:6"), ui("Pane.qml:8"), ui("Pane.qml:11")]
    );
    for written in ["\"\"", "\"A\"", "'9'", "\"Z\";"] {
        assert!(key_literal(written), "{written}");
    }
    for written in ["\"AB\"", "\"&\"", "key", "\"a\"", "\"A\" + b"] {
        assert!(!key_literal(written), "{written}");
    }
}

#[test]
fn script_maps_and_bindings_write_qt_words_too() {
    let pane = "Item {\n    id: pane\n    AppMenuItem { id: row }\n    Label { id: note }\n    function go() {\n        \
                row.text = name\n        note.text = name\n        menu.addItem(maker.createObject(pane, {\n            \
                \"text\": name, \"full\": x, \"accessKey\": name\n        }))\n        maker.createObject(pane, \
                { words: name, accessKey: \"K\" })\n    }\n    Binding { target: row; property: \"text\"; value: name \
                }\n    Binding { target: note; property: \"text\"; value: name }\n}\n";
    let row = "MenuItem {\n    id: r\n}\n";
    assert_eq!(
        failing(&[(ui("AppMenuItem.qml"), row), (ui("Pane.qml"), pane)]),
        [
            ui("Pane.qml:6"),
            ui("Pane.qml:9"),
            ui("Pane.qml:9"),
            ui("Pane.qml:13")
        ]
    );
}

#[test]
fn a_controls_qt_words_are_read_by_tests_alone() {
    let pane = "Item {\n    AppMenuItem { id: row }\n    Label {\n        text: row.text + row.words\n    }\n    \
                readonly property string shown: card.pushRow.text\n}\n";
    let row = "MenuItem {\n    id: r\n}\n";
    let test = "crates/platitude-app/tests/qml/tst_pane.qml";
    assert_eq!(
        failing(&[
            (ui("AppMenuItem.qml"), row),
            (ui("Pane.qml"), pane),
            (test.to_string(), pane)
        ]),
        [ui("Pane.qml:4")]
    );
}

#[test]
fn a_combo_box_draws_its_own_rows_and_no_popup_goes_native() {
    let pane = "Item {\n    ComboBox {\n        model: names\n    }\n    ComboBox {\n        delegate: ItemDelegate {\n        \
                }\n    }\n    AppMenu {\n        popupType: Popup.Native\n    }\n}\n";
    assert_eq!(
        failing(&[(ui("Pane.qml"), pane)]),
        [ui("Pane.qml:2"), ui("Pane.qml:10")]
    );
}

#[test]
fn a_brace_closing_back_into_a_body_mid_line_is_counted() {
    // After a block (4, 20), a group (6, 8) or an object (10), and once back past a parenthesis a value opened
    // (13, 16): each line goes on in the body with something of its own.
    let pane = lines(&[
        "Item {",
        "    HoverToolButton {",
        "        onClicked: {",
        "            go() } text: row.name",
        "        font {",
        "            bold: true; } text: row.name",
        "        font {",
        "            bold: true } accessKey: row.key",
        "        contentItem: Label {",
        "            text: \"x\" } accessKey: row.key",
        "        width: ({",
        "            a: 1",
        "        }).a; text: row.name",
        "        onPressed: cond ? go({",
        "            a: 1",
        "        }) : pane.stop(); accessKey: row.key",
        "    }",
        "    AppMenu {",
        "        onOpened: {",
        "            go() } title: row.name",
        "    }",
        "}",
    ]);
    assert_eq!(
        failing(&[(ui("HoverToolButton.qml"), BUTTON), (ui("Pane.qml"), &pane)]),
        [
            ui("Pane.qml:4"),
            ui("Pane.qml:6"),
            ui("Pane.qml:8"),
            ui("Pane.qml:10"),
            ui("Pane.qml:13"),
            ui("Pane.qml:16"),
            ui("Pane.qml:20")
        ]
    );
}

#[test]
fn a_brace_in_an_expression_or_after_a_declaration_is_read_as_it_is() {
    // A brace a parenthesis or a bracket keeps in its expression, a `;` inside a parenthesis a value's line before
    // opened, and a brace on a line of its own after what names no object (a function, an enum, script's `try`).
    let pane = lines(&[
        "Item {",
        "    id: pane",
        "    onWidthChanged: Qt.callLater(() => {",
        "        go()",
        "    }, pane)",
        "    onHeightChanged: rows.forEach(function (r) {",
        "        r.go()",
        "    }, pane)",
        "    readonly property var list: [{",
        "        a: 1",
        "    }, pane.extra]",
        "    readonly property string spec: JSON.stringify({",
        "        a: 1",
        "    }, null, 2)",
        "    readonly property var merged: Object.assign({",
        "        a: 1",
        "    }, pane.base)",
        "    readonly property Item cast: ({",
        "        a: 1",
        "    }) as Item",
        "    readonly property bool typed: ({",
        "        a: 1",
        "    } instanceof Object)",
        "    onXChanged: for (",
        "        let i = 0; i < 3; i++) go()",
        "    function label(): string",
        "    {",
        "        return \"x\"",
        "    }",
        "    enum Side",
        "    {",
        "        Left, Right",
        "    }",
        "    Component.onCompleted: {",
        "        try",
        "        {",
        "            go()",
        "        } catch (e) {",
        "        }",
        "    }",
        "}",
    ]);
    assert!(failing(&[(ui("HoverToolButton.qml"), BUTTON), (ui("Pane.qml"), &pane)]).is_empty());
}

#[test]
fn a_name_or_a_value_is_read_however_it_is_spelled() {
    // A map choosing between literals or none is read; one in parentheses is not, nor a key computed from words.
    // `Object.assign` onto an id writes what a binding would; a subscript in a template literal and `?.` reach a
    // name as a dot does; a writer's name is one string; a value begun on the line after its name is read there.
    let pane = lines(&[
        "Item {",
        "    id: pane",
        "    HoverToolButton { id: go }",
        "    Label { id: note }",
        "    Component {",
        "        id: rowMaker",
        "        AppMenuItem {}",
        "    }",
        "    function add(c) {",
        "        rowMaker.createObject(pane, c ? { words: \"a\" } : { words: \"b\" })",
        "        rowMaker.createObject(pane, null)",
        "        rowMaker.createObject(pane, ({ words: \"a\" }))",
        "        rowMaker.createObject(pane, { [\"accessKey\"]: row.key })",
        "        Object.assign(go, { accessKey: row.key })",
        "        Object.assign(go, { text: row.name })",
        "        Object.assign(note, { text: row.name })",
        "        go[`accessKey`] = row.key",
        "        return go?.text",
        "    }",
        "    Binding { target: go; property: \"acc\" + \"essKey\"; value: row.key }",
        "    PropertyAction { targets: [go, pane.other]; property: pane.which; value: row.name }",
        "    property alias accessKey:",
        "        go.accessKey",
        "    property alias key:",
        "        go.accessKey",
        "    HoverToolButton {",
        "        accessKey:",
        "            \"R\"",
        "        text:",
        "            row.name",
        "    }",
        "}",
    ]);
    let row = "MenuItem {\n    id: r\n}\n";
    assert_eq!(
        failing(&[
            (ui("HoverToolButton.qml"), BUTTON),
            (ui("AppMenuItem.qml"), row),
            (ui("Pane.qml"), &pane)
        ]),
        [
            ui("Pane.qml:12"),
            ui("Pane.qml:13"),
            ui("Pane.qml:14"),
            ui("Pane.qml:15"),
            ui("Pane.qml:17"),
            ui("Pane.qml:18"),
            ui("Pane.qml:20"),
            ui("Pane.qml:21"),
            ui("Pane.qml:24"),
            ui("Pane.qml:29")
        ]
    );
}
