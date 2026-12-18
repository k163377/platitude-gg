//! All real-git integration tests, in one binary: `cargo test` runs test
//! binaries one after another, each with its own link. The rule and the
//! subset command are in `.claude/rules/core.md`.

mod support;

mod answer_reads;
mod branch_integration;
mod carried_apply;
mod clone_integration;
mod commit_integration;
mod config_reads;
mod config_unread;
mod details_diff;
mod discards_costs;
mod discards_integration;
mod edge_strings;
mod eol_integration;
mod eol_setting_integration;
mod exec;
mod exec_input;
mod footprint_witness;
mod holders;
mod identity_integration;
mod input_costs;
mod input_ways;
mod integrate_integration;
mod lfs_integration;
mod logparse;
mod preview_integration;
mod pull_integration;
mod push_default_integration;
mod push_refusals;
mod push_source_integration;
mod reachable_integration;
mod ref_files_integration;
mod refs_integration;
mod relied_witnesses;
mod remote_integration;
mod remote_pair_integration;
mod remote_remove_integration;
mod remote_tags_integration;
mod remote_untrack_integration;
mod rename_integration;
mod session_integration;
mod slots;
mod stage_integration;
mod stash_integration;
mod status_integration;
mod tag_integration;
mod trace_record;
mod upstream_here_integration;
mod upstream_integration;
mod worktree_add;
mod worktree_move;
mod worktree_remove;
mod worktree_state;
