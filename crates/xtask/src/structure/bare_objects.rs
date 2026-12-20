//! Every `QtObject` part is the value of a property its owner declares in
//! QML (.claude/rules-refs/app-ui.md「Item の中に置く `QtObject` 製の部品」):
//! Qt's incremental collector may take the storage of one nothing else
//! holds while the page is put together, and every property of it then
//! reads its default, every write to it lost.
//!
//! A part is an object of `QtObject`, or of a type of the tree's that is
//! rooted in it. Two shapes leave it unheld: among its parent's children
//! (the default property), and handed straight to a property the parent
//! declares nowhere in QML — C++ keeps what `containmentMask: QtObject {`
//! gives it, and no storage refers to it. A list a property declares holds
//! what stands in it, and what a `Component` holds is a template, no object
//! of the page — in a `Component {`, and given without one where Qt takes a
//! component (`delegate`, `sourceComponent`).
//!
//! An object of C++'s with a state of its own (`Timer { property … }`) is
//! not read: the rule names none.
//!
//! The product's QML, the harness's and the tests' are read, and a line
//! whose place in its file cannot be made out is named: what stands there
//! would go unread.

use std::collections::BTreeMap;
use std::path::Path;

use crate::qml::{Doc, Object, Place};

/// The QML read. A type's name is looked up in this order.
const READ: [&str; 3] = [
    "crates/platitude-app/src/ui",
    "crates/platitude-app/src/auto",
    "crates/platitude-app/tests",
];
/// Qt's properties of type `Component` a part can be the template of. The
/// others (`header`, `highlight`, …) are built as Items.
const TEMPLATES: [&str; 2] = ["delegate", "sourceComponent"];
/// Qt's types whose children are a template: `Component`, and those whose
/// default property is `delegate`.
const OF_A_TEMPLATE: [&str; 5] = [
    "Component",
    "DelegateChoice",
    "DelegateModel",
    "Instantiator",
    "Repeater",
];
/// Where a failing line sends its reader.
pub(super) const RULE: &str = ".claude/rules-refs/app-ui.md「Item の中に置く `QtObject` 製の部品」";

/// One failure per part nothing holds and per line left unread, and how
/// many QML files were read.
pub(super) fn check(root: &Path) -> Result<(Vec<String>, usize), String> {
    let docs = super::qml_docs(root, &READ)?;
    let mut failures = Vec::new();
    for doc in &docs {
        for line in &doc.unread {
            failures.push(format!(
                "{}:{line}: a line whose place in the file cannot be made out (`crate::qml`) — \
                 an object standing here goes unread",
                doc.path
            ));
        }
    }
    for bare in unheld(&docs) {
        let Bare {
            path,
            line,
            ty,
            on_cpp,
        } = bare;
        let rooted = if ty == "QtObject" {
            String::new()
        } else {
            ", a `QtObject` at its root,".to_string()
        };
        let stands = on_cpp.map_or_else(
            || "stands among its parent's children".to_string(),
            |name| format!("is handed straight to `{name}`, which no QML of its parent's declares"),
        );
        failures.push(format!(
            "{path}:{line}: a `{ty}`{rooted} {stands} — Qt's collector may take its storage while \
             the page is put together. Make it the value of a property of the parent's own, \
             `readonly property {ty} <its id, or its role>: {ty} {{ … }}`, and name that where it \
             is handed on ({RULE})"
        ));
    }
    Ok((failures, docs.len()))
}

/// One part nothing holds.
#[derive(Debug, PartialEq, Eq)]
struct Bare {
    path: String,
    line: usize,
    ty: String,
    /// The C++ property it is handed straight to; `None` for a child.
    on_cpp: Option<String>,
}

/// Every part of `docs` nothing holds, in order.
fn unheld(docs: &[Doc]) -> Vec<Bare> {
    let types = Types::of(docs);
    let mut found = Vec::new();
    for (at, doc) in docs.iter().enumerate() {
        for object in &doc.objects {
            let Some(parent) = object.parent.map(|parent| &doc.objects[parent]) else {
                continue;
            };
            let on_cpp = match &object.place {
                Place::Child if !OF_A_TEMPLATE.contains(&types.root_type(at, &parent.ty)) => None,
                Place::Value(name)
                    if !TEMPLATES.contains(&name.as_str()) && !types.declares(at, parent, name) =>
                {
                    Some(name.clone())
                }
                _ => continue,
            };
            if types.root_type(at, &object.ty) == "QtObject" {
                found.push(Bare {
                    path: doc.path.clone(),
                    line: object.line,
                    ty: object.ty.clone(),
                    on_cpp,
                });
            }
        }
    }
    found
}

/// The types the tree declares: each file's, by its name, and the inline
/// components of a file, known by their name inside it.
struct Types<'a> {
    docs: &'a [Doc],
    files: BTreeMap<&'a str, usize>,
}

impl<'a> Types<'a> {
    fn of(docs: &'a [Doc]) -> Self {
        let mut files = BTreeMap::new();
        for (at, doc) in docs.iter().enumerate() {
            files.entry(doc.name.as_str()).or_insert(at);
        }
        Types { docs, files }
    }

    /// The object the type `ty` is, read in the file `at`, with the file
    /// that declares it; `None` for a type of Qt's or of C++'s.
    fn rooted(&self, at: usize, ty: &str) -> Option<(usize, &'a Object)> {
        let inline = self.docs[at]
            .objects
            .iter()
            .find(|object| matches!(&object.place, Place::Component(name) if name == ty))
            .map(|object| (at, object));
        inline.or_else(|| {
            let file = *self.files.get(ty)?;
            let root = self.docs[file].objects.first()?;
            // A file may be rooted in the type of Qt's it is named after.
            (root.ty != ty).then_some((file, root))
        })
    }

    /// The type of Qt's or of C++'s the type `ty`, read in the file `at`,
    /// ends in.
    fn root_type<'t>(&'t self, at: usize, ty: &'t str) -> &'t str {
        let (mut at, mut ty) = (at, ty);
        while let Some((file, root)) = self.rooted(at, ty) {
            (at, ty) = (file, &root.ty);
        }
        ty
    }

    /// Whether `object`, of the file `at`, has a property `name` declared
    /// in QML: by its own body, or by a type of the tree's it is.
    fn declares(&self, at: usize, object: &'a Object, name: &str) -> bool {
        let (mut at, mut object) = (at, object);
        loop {
            if object.props.iter().any(|prop| prop.name == name) {
                return true;
            }
            match self.rooted(at, &object.ty) {
                Some(up) => (at, object) = up,
                None => return false,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qml;

    /// The parts nothing holds in `text`, beside a part `Ask` and a part
    /// `Pane` declaring `ask`: each by its line, its type and the C++
    /// property it is handed to.
    fn bare(text: &str) -> Vec<(usize, String, Option<String>)> {
        let docs = [
            ("Pane.qml", text),
            ("Ask.qml", "QtObject {\n    property bool up: false\n}\n"),
            ("LaterAsk.qml", "Ask {\n}\n"),
            ("Box.qml", "Item {\n    property QtObject ask: null\n}\n"),
            ("WideBox.qml", "Box {\n}\n"),
            ("Asks.qml", "Instantiator {\n}\n"),
        ]
        .map(|(path, text)| qml::parse(path, text));
        unheld(&docs)
            .into_iter()
            .map(|found| (found.line, found.ty, found.on_cpp))
            .collect()
    }

    fn one(line: usize, ty: &str, on_cpp: Option<&str>) -> Vec<(usize, String, Option<String>)> {
        vec![(line, ty.to_string(), on_cpp.map(str::to_string))]
    }

    #[test]
    fn a_child_is_found_whatever_type_it_ends_in_qt_object_by() {
        for ty in ["QtObject", "Ask", "LaterAsk", "Ui.Ask"] {
            let text = format!("Item {{\n    Row {{\n        {ty} {{\n        }}\n    }}\n}}\n");
            let last = ty.trim_prefix("Ui.");
            assert_eq!(bare(&text), one(3, last, None), "{ty}");
        }
        let inline = "Item {\n    component Rows: Ask {\n    }\n    Rows {\n    }\n}\n";
        assert_eq!(bare(inline), one(4, "Rows", None));
    }

    #[test]
    fn one_handed_straight_to_a_cpp_property_is_found() {
        assert_eq!(
            bare("MouseArea {\n    containmentMask: QtObject {\n    }\n}\n"),
            one(2, "QtObject", Some("containmentMask"))
        );
        assert_eq!(
            bare("Item {\n    parts {\n        mask: Ask {\n        }\n    }\n}\n"),
            one(3, "Ask", Some("parts.mask"))
        );
        assert_eq!(
            bare("Item {\n    data: [\n        Ask {\n        }\n    ]\n}\n"),
            one(3, "Ask", Some("data"))
        );
    }

    #[test]
    fn the_value_of_a_declared_property_passes_wherever_it_is_declared() {
        for held in [
            "readonly property Ask ask: Ask { id: ask }",
            "property list<Ask> asks: [Ask {}, Ask {}]",
            "Box { ask: Ask {} }",
            "WideBox { ask: QtObject {} }",
            "property QtObject mask: QtObject {}\n    containmentMask: pane.mask",
        ] {
            let text = format!("Item {{\n    id: pane\n    {held}\n}}\n");
            assert_eq!(bare(&text), [], "{held}");
        }
    }

    #[test]
    fn a_template_passes_however_it_is_written() {
        for template in [
            "Component { Ask {} }",
            "property Component ask: Ask {}",
            "Loader { sourceComponent: Ask {} }",
            "Instantiator { delegate: QtObject {} }",
            "Instantiator { QtObject {} }",
            "Asks { Ask {} }",
        ] {
            let text = format!("Item {{\n    {template}\n}}\n");
            assert_eq!(bare(&text), [], "{template}");
        }
        let inside = "Loader {\n    sourceComponent: Item {\n        Ask {\n        }\n    }\n}\n";
        assert_eq!(bare(inside), one(3, "Ask", None));
    }

    #[test]
    fn an_object_of_cpp_s_passes() {
        let text =
            "Item {\n    Timer {\n        property bool due: false\n    }\n    Box {\n    }\n}\n";
        assert_eq!(bare(text), []);
    }
}
