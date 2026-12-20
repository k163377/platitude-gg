//! `cargo xtask structure` — the per-file length backstop of
//! .claude/rules/structure.md §長さの閾値, counted by machine.
//!
//! Twenty other questions of how the tree is divided and written are
//! counted here too:
//! the product's QML may not name a harness type ([`modules`]), a
//! singleton past the tokens stands in a module of its own that only its
//! readers import ([`singletons`]), the app's
//! Rust may not look a `_PGG_*` variable up outside the module that owns
//! them ([`env`]), the product's QML closes no popup but its own
//! ([`popups`]), every text box the product declares
//! hands its right-click and its menu key to the product's menu
//! ([`textboxes`]), every mark drawn by hand stands on `InkCanvas`
//! ([`canvases`]), the repository's words are drawn by `PlainTextLabel`
//! and never by a label guessing its format ([`labels`]), a control's
//! `text` / `title`, which Qt reads as an access key's markup, holds the
//! key the app gives and no words ([`keys`]), the core
//! matches git's words only against the messages of its table
//! ([`relied_messages`]), the tooling stands its throwaway trees only
//! where a sweep reaches them ([`throwaway`]), and a right-click menu's
//! rows and reasons travel in core's words alone, each reason said in a
//! sentence of its own ([`menu_words`]), the page asks the doors by the
//! words the tab spells them in ([`door_words`]), a relation the types
//! hold is spelled in text by its one file alone ([`confined`]), a
//! placement a part works out is not written again by the parts that use
//! it ([`placements`]), no QML function is put off a turn by
//! `Qt.callLater` itself ([`deferrals`]), every `QtObject` part is the
//! value of a property its owner declares ([`bare_objects`]), no property
//! is declared under a name a QML type it is rooted in has
//! ([`covered_names`]), what stands in a seat built late is read into
//! only where the seat is built ([`late_seats`]), what the application
//! holds of a write names no bridge ([`bridgeless`]), and no QML file has
//! more lines past the width than it is pinned at ([`widths`]).
//!
//! The fn half of the same § is left to clippy's `too_many_lines`.

mod bare_objects;
mod bridgeless;
mod canvases;
mod confined;
mod covered_names;
mod deferrals;
mod door_words;
mod env;
pub(crate) mod keys;
pub(crate) mod labels;
mod late_seats;
mod lengths;
mod menu_words;
mod modules;
mod placements;
mod popups;
mod ratchet;
mod relied_messages;
mod run;
pub(crate) mod singletons;
mod source;
mod textboxes;
mod throwaway;
mod types;
mod widths;

use crate::command::{self, Permission, Where};
use source::{collect, qml_docs, relative, without_comments_and_strings};

pub use run::run;

pub(crate) static STRUCTURE: command::Command = command::Command {
    id: "structure.lengths",
    call: "structure",
    purpose: "the per-file length backstop, and what the tree spends on comments",
    run_in: Where::Either,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static COMMANDS: &[&command::Command] = &[&STRUCTURE];
