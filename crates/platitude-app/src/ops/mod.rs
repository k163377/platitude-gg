//! The application's own half of a write: what the screen holds from the
//! press until the answer, and which answer puts it down.
//!
//! Plain Rust — no `qtbridge`, session or repository — so the transitions
//! run under a bare `cargo test`. The bridge's half is held by
//! `cargo xtask structure` (`structure::bridgeless`): the record a value
//! crosses as stands outside this module, in `encode` (`encode::answers`)
//! or with the model that hands it over (`models::repo_tab::records`).
//!
//! A write is named by the id the queue accepted it under
//! (`platitude_core::OperationId` as the bridge carries it: never zero, and
//! `None` where the queue accepted nothing). The id is the whole of the
//! match — whatever else answered is somebody else's.
//!
//! Where an owner is held follows what it holds. The rows a delete took off
//! the screen are the tab's ([`StandIn`], kept per tab by the hub —
//! `hub::stand_in`), because a page is taken down behind the tab in front
//! (`Main.qml`) while the rows stay gone. They outlive the session too
//! ([`StandIn::session_gone`]), as the write they wait on does. The file
//! rows a stage or a discard moved, and the parts of the open diff, are the
//! hub's too ([`StageAhead`] — `hub::stage_ahead`), for another reason:
//! five models draw them, each asking as it draws in a drain of its own.
//! What one page's own boxes wait on is that page's ([`Answers`], kept on
//! the tab model the boxes belong to): a page that went away has nothing
//! left to empty or walk anybody off.
//!
//! Bringing one more operation here takes three steps that only work
//! together: the slot that asks for the write records what is pending
//! itself, under the id the queue accepted (no announcing signal such as
//! `deleting(kind, id)`); the answer is handed out by that id from
//! `drain::settle_write` (no guessing from the order of `writeSeq`); and
//! the owner is held where what it holds lives (above). A press of the
//! page's is one arm of [`Asked`], which says what it keeps and what its
//! answer leaves standing; `StandIn`, `StageAhead` and `DiffReread` are
//! other kinds. QML is left with handing out the picture and saying that an edge
//! came (`listingDrawn`, `takeStashLanding`, `takeCommitLanding`,
//! `takeDiffRead`).

mod answers;
mod diff_reread;
mod menu_stand;
mod outs;
mod stage_ahead;
mod stage_parts;
mod stand_in;
#[cfg(test)]
mod tests;

pub use answers::{
    Answered, Answers, Asked, Carry, Kind, NameBox, Outcome, PressesOut, Renamed, TagPair, Waits,
};
pub use diff_reread::DiffReread;
pub use menu_stand::{MenuStands, Moved, Over};
pub use outs::{Finished, Outs};
pub use stage_ahead::{DiffPart, DiffRead, Picture, Reach, Reader, Side, StageAhead};
pub use stage_parts::{Part, PartVerb, Spot};
pub use stand_in::{Row, Rows, Shown, StandIn, rows_taken};
