//! The QML types the tree declares, looked up by the name a file says them
//! by.

use std::collections::BTreeMap;
use std::iter::successors;

use crate::qml::{Doc, Place};

/// The QML of the tree: the product's, the harness's and the tests'. A
/// type's name is looked up in this order.
pub(super) const READ: [&str; 3] = [
    "crates/platitude-app/src/ui",
    "crates/platitude-app/src/auto",
    TESTS,
];
/// The tests', whose types the app's files do not see: a stand-in for a type
/// of Rust's goes by its name (`tests/qml/stubs`), and the app's own files
/// mean Rust's.
const TESTS: &str = "crates/platitude-app/tests";

/// The types the tree declares: each file's, by its name, and the inline
/// components of a file, known by their name inside it.
pub(super) struct Types<'a> {
    docs: &'a [Doc],
    files: BTreeMap<&'a str, usize>,
}

impl<'a> Types<'a> {
    pub(super) fn of(docs: &'a [Doc]) -> Self {
        let mut files = BTreeMap::new();
        for (at, doc) in docs.iter().enumerate() {
            files.entry(doc.name.as_str()).or_insert(at);
        }
        Types { docs, files }
    }

    /// The object the type `ty` is, read in the file `at`: the file that
    /// declares it, and the object in it; `None` for a type of Qt's or of
    /// C++'s.
    fn rooted(&self, at: usize, ty: &str) -> Option<(usize, usize)> {
        let inline = self.docs[at]
            .objects
            .iter()
            .position(|object| matches!(&object.place, Place::Component(name) if name == ty))
            .map(|object| (at, object));
        inline.or_else(|| {
            let of_a_test = |file: usize| self.docs[file].path.starts_with(TESTS);
            let file = *self.files.get(ty)?;
            if of_a_test(file) && !of_a_test(at) {
                return None;
            }
            let root = self.docs[file].objects.first()?;
            // A file may be rooted in the type of Qt's it is named after.
            (root.ty != ty).then_some((file, 0))
        })
    }

    /// The objects of the tree's an object of the type `ty`, read in the
    /// file `at`, is: the type's own, the one that is rooted in, and so on
    /// up to Qt's or C++'s, each with the file that declares it.
    pub(super) fn bases(&self, at: usize, ty: &str) -> impl Iterator<Item = (usize, usize)> {
        successors(self.rooted(at, ty), |(file, object)| {
            self.rooted(*file, &self.docs[*file].objects[*object].ty)
        })
    }

    /// The type of Qt's or of C++'s the type `ty`, read in the file `at`,
    /// ends in.
    pub(super) fn root_type<'t>(&'t self, at: usize, ty: &'t str) -> &'t str {
        self.bases(at, ty)
            .last()
            .map_or(ty, |(file, object)| &self.docs[file].objects[object].ty)
    }
}
