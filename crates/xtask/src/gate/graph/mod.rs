//! The file dependency graph, and the reach of a change read off it
//! (反映前テストの機械化.md §依存木).
//!
//! Nodes are workspace-relative files; a directory node ends in `/`. An
//! edge `a -> b` says a reads b: a `use` path or an inline `crate::` /
//! `super::` / `self::` / `platitude_core::` / bare child-module path that
//! resolves into b's module (through `pub use` re-exports), a string
//! literal naming b's path, an insta snapshot b of a's tests, a QML type
//! name that is b's file, a QML mention of a `#[qobject]` type b defines, a
//! `CARGO_BIN_EXE_<name>` naming the binary b is the root of, an `impl` in
//! b on a type a defines ([`methods`]). A `mod x;` declaration is not an
//! edge, or the declaring crate root or mod.rs would be the hub every file
//! reaches through; for the same reason a crate root defines nothing
//! anybody names
//! (`the_crate_roots_have_no_readers_and_every_path_resolves`).
//!
//! The tests to run are the tests in the reverse closure of the changed
//! files, read by module path, which is what `cargo test`'s filter takes.
//!
//! Everything here over-approximates on purpose: a module is the unit, a
//! glob re-export lands on every file it could mean, and a path that stops
//! resolving early lands on the deepest module it did reach. The one
//! failure it guards against is an edge missing, so unresolvable paths are
//! counted and printed, and no module with code stands unread
//! (`no_module_with_code_stands_unread`).

mod built;
mod complaints;
mod draw;
mod files;
mod literals;
mod methods;
mod model;
mod modules;
mod named;
mod paths;
mod qml;
mod resolve;
#[cfg(test)]
mod tests;
mod text;

pub(crate) use complaints::complaints;
pub(crate) use draw::build;
pub(crate) use files::{collect, is_markdown, stem_of};
pub(crate) use model::{Carried, Graph, Module, Reach};
pub(crate) use qml::qml_files;
