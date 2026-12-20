//! The QML types the tree declares, looked up by the name a file says them
//! by.

use std::collections::BTreeMap;

use crate::qml::{Doc, Object, Place};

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
    pub(super) fn root_type<'t>(&'t self, at: usize, ty: &'t str) -> &'t str {
        let (mut at, mut ty) = (at, ty);
        while let Some((file, root)) = self.rooted(at, ty) {
            (at, ty) = (file, &root.ty);
        }
        ty
    }

    /// Whether `object`, of the file `at`, has a property `name` declared
    /// in QML: by its own body, or by a type of the tree's it is.
    pub(super) fn declares(&self, at: usize, object: &'a Object, name: &str) -> bool {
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
