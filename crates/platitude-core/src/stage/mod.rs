//! Staging: [`whole`] runs one command over a list of paths, [`partial`]
//! rebuilds a patch out of the diff a selection was made on, and
//! [`refusal`] is what the second one says when that file has moved.
//! [`endings`] keeps a partial discard off the lines it was not asked about.

mod endings;
mod partial;
mod refusal;
mod whole;

pub use self::partial::{
    PressedOn, apply_partial, apply_partial_on, discard_partial, discard_partial_on, hunk_count,
};
pub use self::whole::{
    DiscardSide, discard_chosen, discard_rows, discard_to_head, discard_working_tree,
    remove_untracked, stage_all, stage_conflicted, stage_paths, unstage_all, unstage_paths,
    with_old_names,
};
