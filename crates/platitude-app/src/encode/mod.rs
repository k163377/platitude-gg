//! Pure shaping helpers: core DTOs → what the QML layer reads, in the
//! shapes `wire` defines — nothing crosses the bridge as a string to be
//! taken apart.

mod answers;
mod checkout;
mod columns;
mod counts;
mod discards;
mod far;
mod graph;
mod identity;
mod labels;
mod landing;
mod markup;
mod mates;
mod menu;
mod metatype;
mod pressed;
mod push;
mod remote;
mod routing;
mod rows;
mod select;
mod stand;
mod tally;
mod text_end;
mod tree;
mod wire;
mod words;

#[cfg(test)]
mod tests;

pub use checkout::{NotTracked, SwitchMove};
pub use columns::{Candidates, widest_lines};
pub use counts::shown_count;
pub use discards::{DiscardRows, discard_key, discard_rows, look_word, shown_matches};
pub(crate) use far::{put_far, read_far};
pub use graph::{Lanes, avatar_code, conflict_side_colors, lanes_of, spell_lanes, tail_lanes};
pub use identity::{Identity, author_replaced, two_people};
pub(crate) use labels::pr_set;
pub use labels::{
    Chips, chips_of, chips_shown, gone_keys, named_kind_word, ref_kind_word, row_click_key,
};
pub use landing::{Landed, Landing};
pub use markup::{
    Runs, plain_byte, plain_char, plain_ranges, source_byte, source_char, spelled_place,
    spelled_ranges,
};
pub use mates::{Mates, mates_of};
pub use menu::MenuAnswer;
pub use pressed::{MoveOver, ReadFailure, RowMoved, space_word};
pub use push::PushRecord;
pub use routing::{KeyedFile, Routing, Run, file_key, file_of_key};
pub use rows::{
    DiffRow, LineMarks, Marks, Opened, SplitRow, flatten_opened, is_combined, is_new_file,
    is_unmerged_only, mode_change, pair_rows, whole_only_why,
};
#[cfg(test)]
pub use rows::{flatten_after, flatten_patches};
pub use select::{PartAt, diff_key};
pub use stand::{CommitStand, CommitsHere};
pub use tally::Tally;
pub use text_end::{Ended, TextEnd};
pub use tree::{Reading, Standing, TreeReading};
pub(crate) use wire::{
    Fields, Listed, One, Optional, Record, acted_oid, bridge_id, field, has_field, move_seen,
    oid_arg, oid_text, optional_field, optional_record, optional_text, pinned_oid, unread_word,
};
// `EndingWords` is not re-exported: no caller names it, and in this private
// module a `pub use` nobody names is an unused import.
pub use words::{ending_words, human_size, rename_source};
