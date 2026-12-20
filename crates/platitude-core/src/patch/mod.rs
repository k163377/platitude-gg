//! Partial-patch construction for hunk- and line-level staging.
//!
//! Works on the raw bytes of a `git diff` run: rebuilding from
//! [`crate::parse::diff`] would lose bytes `git apply` cares about (a CRLF
//! file's `\r`, trailing whitespace, the index header). Hunk and line
//! positions match what the parser yields for the same bytes, so the UI
//! selects on the parsed model while the patch is rebuilt from source.
//!
//! [`scan`] cuts the bytes into files and hunks, writing a hunk out again is
//! [`render`], and the file's header fitted to what the hunks left is
//! [`header`]; [`build`] puts the selected ones together.
//!
//! A selection of only an addition after a file's unterminated last line
//! (no trailing newline) has no form as a unified diff. Do not work round
//! it by adding the lines it rests on to the selection: putting lines the
//! reader did not choose into the index unasked does more harm.

mod build;
mod header;
mod render;
mod scan;
mod select;

pub use build::build_partial;
pub use scan::{hunk_count, is_combined};
pub use select::{HunkSelect, PatchSide};

#[cfg(test)]
mod tests;
