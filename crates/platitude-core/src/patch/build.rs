//! The patch of a selection, put together file by file.

use super::render::{Tally, render_hunk};
use super::scan::{push_line, split_files};
use super::{HunkSelect, PatchSide, header};

/// Builds a patch containing only the selected hunks/lines.
///
/// Returns `None` when the selection produces nothing to apply (no matching
/// hunk, or every selected hunk collapsed to pure context).
pub fn build_partial(raw: &[u8], selects: &[HunkSelect], side: PatchSide) -> Option<Vec<u8>> {
    let files = split_files(raw);
    let mut out: Vec<u8> = Vec::with_capacity(raw.len());
    let mut hunk_index = 0usize;

    for file in &files {
        let mut file_out: Vec<u8> = Vec::new();
        let mut tally = Tally::default();
        for hunk in &file.hunks {
            let index = hunk_index;
            hunk_index += 1;
            let Some(select) = selects.iter().find(|s| s.hunk == index) else {
                continue;
            };
            if let Some(rendered) = render_hunk(hunk, select, side, &mut tally) {
                file_out.extend_from_slice(&rendered);
            }
        }
        if file_out.is_empty() {
            continue;
        }
        for line in header::fitted(&file.header, side, &tally) {
            push_line(&mut out, &line);
        }
        out.extend_from_slice(&file_out);
    }

    (!out.is_empty()).then_some(out)
}
