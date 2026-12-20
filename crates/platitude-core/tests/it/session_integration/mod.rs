//! End-to-end RepoSession tests on real temp repositories.
//!
//! What the tests open and watch it with lives in [`crate::support::session`];
//! a helper used by one module only stays in that module.

// Test scaffolding may panic; `allow-*-in-tests` only covers `#[test]` fns.
// An inner attribute here covers the child modules too.
#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

mod amend_watch;
mod auto_fetch;
mod branch_renames;
mod carried;
mod carried_moved;
mod carry_integrate;
mod carry_landed;
mod carry_move;
mod carry_rewrite;
mod command_log;
mod commit_told;
mod delete_reads;
mod delete_stand_in;
mod details;
mod details_order;
mod diff_reads;
mod discard_record;
mod discard_shown;
mod head;
mod head_reach;
mod head_renames;
mod held_to_the_press;
mod held_to_the_stop;
mod helper_binary;
mod hidden;
mod identity_read;
mod identity_shown;
mod merge_tools;
mod moved_branch;
mod opening_held;
mod operations;
mod paced;
mod page_reads;
mod part_burst;
mod pass_watch;
mod pictures;
mod pressed_row;
mod published;
mod query;
mod rebuild;
mod refresh_reads;
mod rewrote;
mod settlement;
mod shallow;
mod shown_hidden;
mod silent_walk;
mod standing_op;
mod standing_reads;
mod stash_apply;
mod stash_over_work;
mod stream;
mod undrawn;
mod window;
mod write_burst;
mod write_give_up;
mod write_order;
mod write_queue;
