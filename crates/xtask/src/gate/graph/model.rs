//! The graph as it stands once drawn: its nodes and edges, how much of a
//! change each carries, and the two closures read off them — what a change
//! reaches, and what a step's key names.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::files::is_markdown;
use super::literals::{literal_bases, path_shaped};
use super::modules::{cfg_holds, lexical};
use super::text::string_bodies;

#[derive(Clone, Debug)]
pub(crate) struct Module {
    /// `platitude_core`, `platitude_app`, `xtask`, or — for the binaries
    /// that are each a crate of their own — `platitude_core::it`,
    /// `platitude_core::pgg_todo_editor`.
    pub krate: String,
    /// Module path from the crate root, empty at the root.
    pub path: Vec<String>,
    /// The cargo package (`-p`).
    pub package: String,
    /// The `--test` name for an integration binary; None for the lib/bin.
    pub test_binary: Option<String>,
    /// Tests are defined in the file itself ([`super::named::defines_tests`]).
    pub has_tests: bool,
}

#[derive(Default)]
pub(crate) struct Graph {
    pub deps: BTreeMap<String, BTreeSet<String>>,
    pub rdeps: BTreeMap<String, BTreeSet<String>>,
    pub modules: BTreeMap<String, Module>,
    /// (krate, module path) -> file
    pub(super) index: BTreeMap<(String, Vec<String>), String>,
    /// crate ident -> root file, for the crates another crate can name.
    pub(super) crate_roots: BTreeMap<String, String>,
    /// (package, bin name) -> the bin's root file. Nothing `use`s a
    /// binary, so this is what a `CARGO_BIN_EXE_<name>` resolves through.
    pub(super) binaries: BTreeMap<(String, String), String>,
    /// file -> the child modules it declares, which its own code names bare.
    pub(super) children: BTreeMap<String, BTreeSet<String>>,
    /// file -> exported name -> the path it re-exports.
    pub(super) reexports: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    /// file -> the paths it re-exports by glob.
    pub(super) globs: BTreeMap<String, Vec<Vec<String>>>,
    /// reader -> the files it reads only as the `pub use` that binds a
    /// name it takes to the file defining it
    /// ([`super::resolve::Resolved::bindings`]).
    pub(crate) bindings: BTreeMap<String, BTreeSet<String>>,
    /// reader -> the files it takes only as they stand: named in a string,
    /// a snapshot its tests compare against, a bin its tests shoot, and
    /// what a directory node holds ([`Carried::AsData`]).
    pub(crate) read_as_data: BTreeMap<String, BTreeSet<String>>,
    /// module file -> the `cfg` predicates on the target system its `mod`
    /// declaration stands under, and its ancestors' ([`cfg_holds`]).
    pub(crate) only_on: BTreeMap<String, Vec<String>>,
    /// reader -> the files only its tests read: what its `#[cfg(test)]`
    /// items alone name (`built::test_only`), and the snapshots its tests
    /// compare against. No build of the reader reads them
    /// ([`Graph::built_inputs`]).
    pub(crate) test_only: BTreeMap<String, BTreeSet<String>>,
    /// module file -> the path of the module its test tree starts at, for
    /// a file a test build alone compiles: the outermost of the modules it
    /// stands in, itself among them, that `#[cfg(test)]` declares.
    pub(super) test_trees: BTreeMap<String, Vec<String>>,
    pub unresolved: Vec<(String, String)>,
    /// `#[qobject]` type names the app defines -> file.
    pub(super) app_types: BTreeMap<String, String>,
}

/// How much of a change a file is handed.
///
/// Code that names a file in a string, or shoots a binary, takes the file
/// as it stands — bytes off the disk, a program to run — and its own code
/// does not change with it, nor does the code of anything reading that
/// code ([`Graph::read_as_data`]). So such a reader, and every reader past it,
/// is handed the change as data.
///
/// The product reaches the tooling only that way (nothing outside the
/// product compiles it), and an integration binary points its tool at a
/// sandbox it laid out itself, so a product change handed on to a tool
/// stops at an integration binary's modules. Any other data goes on into
/// them: a binary reads a non-product file off the real tree (the hook
/// script `tests/gate` copies into its sandbox) and runs the real bin.
/// Without the stop, every app or core change would owe the gate's
/// sandbox tests on both sides, since the composition reads the app.
///
/// The selection reads the difference too: a file handed data did not
/// change, so a step that file's name selects (the verbs through
/// `verify` / `demo`, the wedge through its record) is owed only by a
/// file handed `Whole`, and so is clippy, which
/// reads code alone; the tests of a file handed data are owed either way
/// — a test of it may read the data. A dependency named only under
/// `#[cfg(test)]` is likewise handed as data: it owes the tests but does
/// not change the reader's running code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Carried {
    /// A product file, as a tool that does not build it reads it.
    AsProductFile,
    /// A file read as it stands or only by tests, and its readers.
    AsData,
    /// The change itself, or code built from it.
    Whole,
}

type Handed = (String, Carried);

/// The reach of a change: each file under the most it was handed.
pub(crate) type Reach = BTreeMap<String, Carried>;

/// Whether a file is part of the product — the two crates the app is
/// built from, tests and all.
fn is_product(file: &str) -> bool {
    // Spelled in pieces: a whole path here would be read as this file
    // reading the product.
    ["platitude-app", "platitude-core"]
        .iter()
        .any(|name| file.starts_with(&format!("crates/{name}/")))
}

/// Whether `reader` takes `file` as data off the disk: a product file
/// read by a file outside the product ([`Carried::AsProductFile`]).
fn as_data(file: &str, reader: &str) -> bool {
    is_product(file) && !is_product(reader)
}

/// `file` taken out of what `marks` holds of `reader`'s reads.
fn unmark(marks: &mut BTreeMap<String, BTreeSet<String>>, reader: &str, file: &str) {
    if let Some(files) = marks.get_mut(reader) {
        files.remove(file);
        if files.is_empty() {
            marks.remove(reader);
        }
    }
}

impl Graph {
    /// `from` reads `to` as code; a read as data of the same file gives way.
    pub(super) fn edge(&mut self, from: &str, to: &str) {
        if from == to || is_markdown(to) {
            return;
        }
        self.deps
            .entry(from.to_string())
            .or_default()
            .insert(to.to_string());
        unmark(&mut self.read_as_data, from, to);
    }

    /// `to` holds methods of a type `from` defines ([`super::methods`]): a
    /// read as code, over whatever less `from` reads `to` as beside it.
    /// With `tests_alone` a test build alone has the methods, and a read
    /// that already stands is the more — but for one of the names bound
    /// there, which hands on nothing of what the methods call: no mark says
    /// "bound, and read by the tests", so it is made a read of the file.
    pub(super) fn methods_edge(&mut self, from: &str, to: &str, tests_alone: bool) {
        let bound = self.bound_only(from, to);
        if from == to || (tests_alone && !bound && self.reads_as_code(from, to)) {
            return;
        }
        self.edge(from, to);
        unmark(&mut self.bindings, from, to);
        if !tests_alone {
            unmark(&mut self.test_only, from, to);
        } else if !bound {
            self.test_only
                .entry(from.to_string())
                .or_default()
                .insert(to.to_string());
        }
    }

    /// `from` takes `to` as it stands ([`Carried::AsData`]), unless it
    /// already reads it as code.
    pub(super) fn data_edge(&mut self, from: &str, to: &str) {
        if from == to || is_markdown(to) || self.reads_as_code(from, to) {
            return;
        }
        self.deps
            .entry(from.to_string())
            .or_default()
            .insert(to.to_string());
        self.read_as_data
            .entry(from.to_string())
            .or_default()
            .insert(to.to_string());
    }

    pub(super) fn reads_as_code(&self, reader: &str, file: &str) -> bool {
        self.deps
            .get(reader)
            .is_some_and(|read| read.contains(file))
            && !self.takes_as_data(reader, file)
    }

    fn takes_as_data(&self, reader: &str, file: &str) -> bool {
        self.read_as_data
            .get(reader)
            .is_some_and(|data| data.contains(file))
    }

    /// Everything that reads one of `changed`, transitively, plus
    /// `changed` itself, each under the most it was handed. A QML node
    /// hands on only to QML readers and to directory nodes (a Rust test
    /// reading the QML tree off the disk), and a product file read off
    /// the disk stops at an integration binary ([`Carried`]).
    pub(crate) fn reach(&self, changed: &[String]) -> Reach {
        Self::most(self.walk(changed, None))
    }

    /// [`Graph::reach`] as a build for `os` (`std::env::consts::OS`) reads
    /// it: a module compiled only elsewhere is no code of this system's,
    /// so it is not in the reach and no code reading it is handed anything
    /// by it. What reads it as it stands still is (a test opening it).
    pub(crate) fn reach_on(&self, changed: &[String], os: &str) -> Reach {
        let mut reach = Self::most(self.walk(changed, Some(os)));
        reach.retain(|file, _| self.compiled_on(file, os));
        reach
    }

    fn most(handed: BTreeMap<Handed, Option<Handed>>) -> Reach {
        let mut reach = Reach::new();
        for (file, carried) in handed.into_keys() {
            let most = reach.entry(file).or_insert(carried);
            *most = (*most).max(carried);
        }
        reach
    }

    /// Whether a build for `os` compiles `file`: every predicate its
    /// declarations stand under holds there, or says nothing of the
    /// system.
    pub(crate) fn compiled_on(&self, file: &str, os: &str) -> bool {
        self.only_on
            .get(file)
            .is_none_or(|predicates| predicates.iter().all(|p| cfg_holds(p, os) != Some(false)))
    }

    /// What read `gone` — files the tree under `root` no longer holds, which
    /// no edge read off it leads to ([`super::literals::literal_paths`]
    /// resolves only what is there): every module a string of which still
    /// names one, as [`super::literals::literal_paths`] would have resolved
    /// it, and every directory node that held one.
    pub(crate) fn naming(&self, root: &Path, gone: &BTreeSet<String>) -> BTreeSet<String> {
        let mut readers: BTreeSet<String> = self
            .rdeps
            .keys()
            .filter(|node| node.ends_with('/') && gone.iter().any(|file| file.starts_with(*node)))
            .cloned()
            .collect();
        // An integration binary's strings lay out its own sandbox (`build`).
        let modules = self
            .modules
            .iter()
            .filter(|(_, module)| module.test_binary.is_none());
        for (file, _) in modules {
            let Ok(text) = std::fs::read_to_string(root.join(file)) else {
                continue;
            };
            let names_one = string_bodies(&text)
                .iter()
                .filter(|literal| path_shaped(literal))
                .any(|literal| {
                    literal_bases(file).iter().any(|base| {
                        let named = lexical(&base.join(literal))
                            .display()
                            .to_string()
                            .replace('\\', "/");
                        gone.contains(&named)
                    })
                });
            if names_one {
                readers.insert(file.clone());
            }
        }
        readers
    }

    /// How `target` got into the reach of `changed`: the chain of readers
    /// from a changed file to it, when there is one.
    pub(crate) fn why(&self, changed: &[String], target: &str) -> Option<Vec<String>> {
        let handed = self.walk(changed, None);
        let mut at = handed
            .keys()
            .filter(|(file, _)| file == target)
            .max_by_key(|(_, carried)| *carried)?
            .clone();
        let mut chain = vec![at.0.clone()];
        while let Some(Some(from)) = handed.get(&at) {
            chain.push(from.0.clone());
            at = from.clone();
        }
        chain.reverse();
        Some(chain)
    }

    /// The reach, breadth first: each file under the most it was handed,
    /// against the file that handed it on (none for a changed file); on
    /// `os`, as [`Graph::reach_on`] reads it.
    fn walk(&self, changed: &[String], os: Option<&str>) -> BTreeMap<Handed, Option<Handed>> {
        let mut handed: BTreeMap<Handed, Option<Handed>> = BTreeMap::new();
        let mut most: BTreeMap<String, Carried> = BTreeMap::new();
        let mut queue: std::collections::VecDeque<Handed> = std::collections::VecDeque::new();
        for file in changed {
            if most.insert(file.clone(), Carried::Whole).is_none() {
                handed.insert((file.clone(), Carried::Whole), None);
                queue.push_back((file.clone(), Carried::Whole));
            }
        }
        while let Some((file, carried)) = queue.pop_front() {
            let Some(readers) = self.rdeps.get(&file) else {
                continue;
            };
            for reader in readers {
                // A binding-only edge owes the facade's own text, not
                // changes to its other exports. The resolved definition
                // already has a direct edge to this reader.
                if self.bound_only(reader, &file) && !changed.contains(&file) {
                    continue;
                }
                if os.is_some_and(|os| {
                    !self.compiled_on(&file, os) && !self.takes_as_data(reader, &file)
                }) {
                    continue;
                }
                let Some(next) = self.hands_on(&file, carried, reader) else {
                    continue;
                };
                if most.get(reader).is_some_and(|had| *had >= next) {
                    continue;
                }
                most.insert(reader.clone(), next);
                handed.insert((reader.clone(), next), Some((file.clone(), carried)));
                queue.push_back((reader.clone(), next));
            }
        }
        handed
    }

    /// What `reader` is handed of a change `file` carries, if anything.
    fn hands_on(&self, file: &str, carried: Carried, reader: &str) -> Option<Carried> {
        if file.ends_with(".qml") && !(reader.ends_with(".qml") || reader.ends_with('/')) {
            return None;
        }
        let carried = if as_data(file, reader) {
            Carried::AsProductFile
        } else if self.takes_as_data(reader, file)
            || self
                .test_only
                .get(reader)
                .is_some_and(|files| files.contains(file))
        {
            carried.min(Carried::AsData)
        } else {
            carried
        };
        (carried != Carried::AsProductFile || !self.sandboxed(reader)).then_some(carried)
    }

    /// Whether `reader` reads `file` only as the `pub use` that binds a
    /// name it takes to the file defining it.
    pub(super) fn bound_only(&self, reader: &str, file: &str) -> bool {
        self.bindings
            .get(reader)
            .is_some_and(|bound| bound.contains(file))
    }

    /// Whether `file` is a module of an integration binary — one that
    /// points its tool at a sandbox it laid out itself.
    fn sandboxed(&self, file: &str) -> bool {
        self.modules
            .get(file)
            .is_some_and(|module| module.test_binary.is_some())
    }

    /// What `files` read, transitively — the inputs a cache key for tests
    /// selected in `files` has to name: what a change would have to touch
    /// to reach them ([`Graph::reach`]). So [`Carried`]'s stop is read
    /// back: past an integration binary's module, a product file a tool
    /// takes as data off the disk is no input (the binary points the tool
    /// at its own sandbox), while the tool's code and a file outside the
    /// product it reads off the real tree are. The QML rule is not read
    /// back: a Rust file naming a QML file keeps it in its key.
    pub(crate) fn inputs(&self, files: &[String]) -> BTreeSet<String> {
        self.closure(files, false)
    }

    /// [`Graph::inputs`] as a run of the binary `files` are compiled into
    /// reads them: the code the build compiles, less what only their tests
    /// read ([`Graph::test_only`]), and the files that code opens as they
    /// stand ([`Carried::AsData`]) — each an input, and nothing its own
    /// code reads one (a directory's files are its id's).
    pub(crate) fn built_inputs(&self, files: &[String]) -> BTreeSet<String> {
        self.closure(files, true)
    }

    /// [`Graph::inputs`], or with `built` [`Graph::built_inputs`].
    fn closure(&self, files: &[String], built: bool) -> BTreeSet<String> {
        // Each file found, with whether a sandboxed module stands between
        // it and a start (`guarded`); found without one, it stays found.
        type Queue = std::collections::VecDeque<(String, bool)>;
        fn take(found: &mut BTreeMap<String, bool>, queue: &mut Queue, file: &str, guarded: bool) {
            if found.get(file).is_some_and(|had| !*had || guarded) {
                return;
            }
            found.insert(file.to_string(), guarded);
            queue.push_back((file.to_string(), guarded));
        }
        let mut found: BTreeMap<String, bool> = BTreeMap::new();
        let mut queue = Queue::new();
        // Files read only as a binding: in the key for their own text, and
        // walked no further (a `pub use` passes no data — `Resolved`); and,
        // built, files opened as they stand.
        let mut bound: BTreeSet<String> = BTreeSet::new();
        for file in files {
            take(&mut found, &mut queue, file, self.sandboxed(file));
        }
        while let Some((reader, guarded)) = queue.pop_front() {
            let Some(read) = self.deps.get(&reader) else {
                continue;
            };
            let tests_alone = self.test_only.get(&reader).filter(|_| built);
            for file in read {
                if (guarded && as_data(file, &reader))
                    || tests_alone.is_some_and(|t| t.contains(file))
                {
                    continue;
                }
                if self.bound_only(&reader, file) || (built && self.takes_as_data(&reader, file)) {
                    bound.insert(file.clone());
                    continue;
                }
                take(
                    &mut found,
                    &mut queue,
                    file,
                    guarded || self.sandboxed(file),
                );
            }
        }
        found.into_keys().chain(bound).collect()
    }
}

#[cfg(test)]
mod tests;
