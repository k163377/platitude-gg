//! No QML object declares a property under a name a type of the tree it is
//! rooted in has already (.claude/rules-refs/app-ui.md「基底型に在る名前で
//! property を宣言しない」): the name is two things then, the new one to
//! whoever reads the object from outside and the base's own to the base.
//!
//! Any of the base's names counts — a property, a function, a signal. A
//! function written over the base's function is no second thing: the base's
//! own calls go to it (`DiffPane.clampY`).
//!
//! The bases read are the tree's own. Over a name of theirs, which is neither
//! final nor virtual unless it says so, Qt says nothing a run prints; over a
//! final or a virtual one of a type of C++'s it speaks as the type loads, and
//! every run reads that (`verify::overrides`).
//!
//! The objects are read wherever they stand, not at a file's root alone. A
//! line whose place in its file cannot be made out is [`bare_objects`]' to
//! name, which reads the same files.
//!
//! [`bare_objects`]: super::bare_objects

use std::path::Path;

use super::types::{READ, Types};
use crate::qml::{Doc, Place, UnitKind};

/// Where a failing line sends its reader.
pub(super) const RULE: &str =
    ".claude/rules-refs/app-ui.md「基底型に在る名前で property を宣言しない」";

/// One failure per property over a base's name, and how many QML files were
/// read.
pub(super) fn check(root: &Path) -> Result<(Vec<String>, usize), String> {
    let docs = super::qml_docs(root, &READ)?;
    let failures = covering(&docs)
        .into_iter()
        .map(|found| {
            let Covering {
                path,
                line,
                name,
                base,
            } = found;
            format!(
                "{path}:{line}: the property `{name}` is declared over `{base}.{name}` — whoever \
                 reads `{name}` off this object gets one, `{base}` goes on with the other. Give \
                 it a name that says what it is here, or use the base's ({RULE})"
            )
        })
        .collect();
    Ok((failures, docs.len()))
}

/// One property declared over a base's name.
#[derive(Debug, PartialEq, Eq)]
struct Covering {
    path: String,
    line: usize,
    name: String,
    /// The type that has the name.
    base: String,
}

/// Every property of `docs` declared over a base's name, in order.
fn covering(docs: &[Doc]) -> Vec<Covering> {
    let types = Types::of(docs);
    let mut found = Vec::new();
    for (at, doc) in docs.iter().enumerate() {
        for object in &doc.objects {
            for prop in &object.props {
                let base = types
                    .bases(at, &object.ty)
                    .find(|(file, base)| has(&docs[*file], *base, &prop.name));
                let Some((file, base)) = base else {
                    continue;
                };
                found.push(Covering {
                    path: doc.path.clone(),
                    line: prop.line,
                    name: prop.name.clone(),
                    base: match &docs[file].objects[base].place {
                        Place::Component(name) => name.clone(),
                        _ => docs[file].name.clone(),
                    },
                });
            }
        }
    }
    found
}

/// Whether the body of the object at `object` of `doc` declares `name`.
fn has(doc: &Doc, object: usize, name: &str) -> bool {
    let body = &doc.objects[object];
    body.props.iter().any(|prop| prop.name == name)
        || body.signals.iter().any(|signal| signal == name)
        || doc.units.iter().any(|unit| {
            unit.kind == UnitKind::Function && unit.object == object && unit.name == name
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qml;

    /// The properties over a base's name in `text`, beside `Row`, which has
    /// a property `seated`, a signal `pressed` and a function `close`, and
    /// `WideRow`, rooted in it: each by its line, its name and the base.
    fn found(text: &str) -> Vec<(usize, String, String)> {
        let docs = [
            ("Pane.qml", text),
            (
                "Row.qml",
                "Item {\n    property bool seated: true\n    signal pressed()\n    \
                 function close() {\n    }\n    Item {\n        property int inner: 0\n    }\n}\n",
            ),
            ("WideRow.qml", "Row {\n    property int wide: 0\n}\n"),
        ]
        .map(|(path, text)| qml::parse(path, text));
        covering(&docs)
            .into_iter()
            .map(|found| (found.line, found.name, found.base))
            .collect()
    }

    fn one(line: usize, name: &str, base: &str) -> Vec<(usize, String, String)> {
        vec![(line, name.to_string(), base.to_string())]
    }

    #[test]
    fn a_property_over_any_name_of_a_base_is_found() {
        for (name, base) in [
            ("seated", "Row"),
            ("pressed", "Row"),
            ("close", "Row"),
            ("wide", "WideRow"),
        ] {
            let text = format!("WideRow {{\n    readonly property bool {name}: false\n}}\n");
            assert_eq!(found(&text), one(2, name, base), "{name}");
        }
    }

    #[test]
    fn it_is_found_wherever_the_object_stands() {
        assert_eq!(
            found("Item {\n    Row {\n        property alias seated: x.y\n    }\n}\n"),
            one(3, "seated", "Row")
        );
        let inline = "Item {\n    component Line: Item {\n        property int at: 0\n    }\n    \
                      Line {\n        property int at: 1\n    }\n}\n";
        assert_eq!(found(inline), one(6, "at", "Line"));
    }

    #[test]
    fn a_name_of_its_own_a_value_and_a_function_written_again_pass() {
        for passes in [
            "property bool offered: true",
            "property int inner: 0",
            "seated: false",
            "required seated",
            "function close() {\n    }",
        ] {
            let text = format!("WideRow {{\n    {passes}\n}}\n");
            assert_eq!(found(&text), [], "{passes}");
        }
    }
}
