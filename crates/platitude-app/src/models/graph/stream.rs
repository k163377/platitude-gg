//! The walk's answers as they arrive — one function per kind of message
//! the feed carries — and what the footer is left saying.
//!
//! Every arm but `Head`, `Stale`, `Silent`, `Undrawn` and `DiscardWalked`
//! (matched by its tip) reads `generation` first and drops what an older
//! stream is still saying: a chunk of a graph this model no longer shows is
//! rows of other commits.

use super::*;

impl GraphModel {
    pub(super) fn drain(&mut self) {
        let Some(feed) = self.feed.clone() else {
            return;
        };
        // The last drain's rows as they stood were read as its stats went
        // out (`rowNowOf`).
        self.prior = None;
        // Whether anything the bindings read moved: an unchanged HEAD
        // report (one follows every write) must not wake them.
        let mut changed = false;
        for msg in feed.drain() {
            match msg {
                // No generation check: HEAD is the repository's, not a
                // stream's.
                GraphMsg::Head(head) => {
                    changed |= self.head_oid != head.oid;
                    self.head_oid = head.oid;
                    continue;
                }
                // No row draws them: a menu asks of them as it stands
                // (`marks.rs`).
                GraphMsg::Shallow(edges) => self.shallow = edges,
                GraphMsg::Undrawn(undrawn) => {
                    self.undrawn = undrawn;
                    self.undrawn_revision += 1;
                }
                GraphMsg::Started { generation } => self.start_walk(generation),
                GraphMsg::Chunk { generation, rows } => self.take_chunk(generation, &rows),
                GraphMsg::Labels { generation, rows } => self.take_labels(generation, rows),
                GraphMsg::Finished {
                    generation,
                    total,
                    elapsed_ms,
                    walked,
                    truncated,
                } => self.finish_walk(generation, total, elapsed_ms, walked, truncated),
                GraphMsg::Replaced {
                    generation,
                    rows,
                    elapsed_ms,
                    walked,
                    truncated,
                } => self.replace_walk(generation, &rows, elapsed_ms, walked, truncated),
                GraphMsg::Relaid {
                    generation,
                    from,
                    rows,
                    walked,
                    truncated,
                } => self.relay_walk(generation, from, &rows, walked, truncated),
                GraphMsg::DiscardWalked { tip } => self.note_provisional_walk(&tip),
                GraphMsg::Failed {
                    generation,
                    message,
                } => self.fail_walk(generation, message),
                // No generation check: the session says this of whatever
                // graph is standing (`log::tell_graph_stale`).
                GraphMsg::Stale { stale } => self.stale = stale,
                // The same: about whatever graph is standing
                // (`log::tell_graph_silent`).
                GraphMsg::Silent { silent } => self.silent = silent,
            }
            changed = true;
        }
        changed |= self.settle_head();
        // Rows came or went under the discard log's entry: where its rows
        // stand is read again (`provisional.rs`).
        if changed && self.provisional_on {
            self.settle_provisional();
        }
        if crate::harness::memprobe::enabled() {
            crate::harness::memprobe::note("graph-rows", self.tab_id, &self.rows);
            crate::harness::memprobe::note_bytes(
                "graph-index",
                self.tab_id,
                self.index.capacity() * size_of::<(Oid, u32)>(),
                self.index.len(),
            );
            // The walk's marks (`marks.rs`), in two lines: the spans grow
            // with the rows and the parent ids with the parenthood, and a
            // merge-heavy history moves only the second.
            crate::harness::memprobe::note_bytes(
                "graph-marks",
                self.tab_id,
                self.marks.capacity() * size_of::<RowMark>(),
                self.marks.len(),
            );
            crate::harness::memprobe::note_bytes(
                "graph-parents",
                self.tab_id,
                self.parent_oids.capacity() * size_of::<Oid>(),
                self.parent_oids.len(),
            );
        }
        if changed {
            self.stats_changed();
        }
    }

    fn start_walk(&mut self, generation: u64) {
        if generation > self.generation {
            self.generation = generation;
            self.reset();
            self.set_aside.clear();
            self.reset_count += 1;
            self.loading = true;
            self.row_total = 0;
            self.walked_total = 0;
            // A walk that fails before its first chunk leaves these
            // standing; the last pass's answer would claim agreement with
            // a status never walked from.
            self.wip_row = false;
            // The query stands; its answers went with the rows, and the
            // chunks re-count them.
            self.match_count = 0;
            self.first_matched = false;
            self.tail_matched = false;
            self.max_lanes = 1;
            self.first_chunk_timed = false;
            self.total_ms = None;
            self.truncated = false;
            // A restart is not the graph the press was made in; it
            // settles a footer of its own.
            self.growing = false;
            self.error = String::new();
            self.failed = false;
            self.started_at = Some(Instant::now());
        }
    }

    fn take_chunk(&mut self, generation: u64, rows: &[LogRow]) {
        if generation != self.generation {
            return;
        }
        if !self.first_chunk_timed
            && let Some(t0) = self.started_at
        {
            let first_chunk_ms = u64::try_from(t0.elapsed().as_millis()).unwrap_or(u64::MAX);
            self.first_chunk_timed = true;
            tracing::info!(first_chunk_ms, "graph first chunk");
        }
        let avatars = crate::hub::AvatarUrls::current();
        let pr = crate::encode::pr_set();
        let mut items: Vec<GraphRowItem> = rows
            .iter()
            .map(|row| to_row_item(row, &avatars, pr))
            .collect();
        for row in rows {
            self.max_lanes = self.max_lanes.max(i32::from(row.width));
        }
        self.mark_incoming(&mut items);
        self.match_count += items.iter().filter(|i| i.matched).count() as i32;
        self.extend_marks(rows);
        self.extend_notified(items);
        self.settle_ends();
        self.row_total = self.rows.len() as i32;
        debug_assert_eq!(self.marks.len(), self.rows.len());
    }

    fn take_labels(
        &mut self,
        generation: u64,
        rows: Vec<(u32, Vec<platitude_core::session::RefLabel>)>,
    ) {
        if generation != self.generation {
            return;
        }
        let pr = crate::encode::pr_set();
        for (row, labels) in rows {
            let idx = row as usize;
            if let Some(existing) = self.rows.get(idx) {
                let mut updated = existing.clone();
                updated.labels = crate::encode::chips_of(&labels, pr);
                // Chip names are searched, so the chips can change a
                // row's match.
                if let Some(query) = &self.query {
                    updated.matched = Self::hits(query, &updated);
                    self.match_count += i32::from(updated.matched) - i32::from(existing.matched);
                }
                self.set(idx, updated);
            }
        }
        self.settle_ends();
    }

    fn finish_walk(
        &mut self,
        generation: u64,
        total: u32,
        elapsed_ms: u64,
        walked: u32,
        truncated: bool,
    ) {
        if generation == self.generation {
            self.settle_footer(total as i32, elapsed_ms, walked, truncated);
            self.rows.shrink_to_fit();
            self.marks.shrink_to_fit();
            self.parent_oids.shrink_to_fit();
            self.index.shrink_to_fit();
            // A pass landed: the stand-in follows HEAD from here, drawn
            // or not (`settle_head`).
            self.pinned_oid = None;
            tracing::info!(total, elapsed_ms, truncated, "graph stream finished");
        }
    }

    pub(super) fn replace_walk(
        &mut self,
        generation: u64,
        rows: &[LogRow],
        elapsed_ms: u64,
        walked: u32,
        truncated: bool,
    ) {
        if generation <= self.generation {
            return; // superseded by a newer stream
        }
        self.generation = generation;
        let avatars = crate::hub::AvatarUrls::current();
        let pr = crate::encode::pr_set();
        let mut items: Vec<GraphRowItem> = rows
            .iter()
            .map(|row| to_row_item(row, &avatars, pr))
            .collect();
        // Before the splice, so each row is notified once, already
        // marked.
        self.mark_incoming(&mut items);
        self.match_count = items.iter().filter(|i| i.matched).count() as i32;
        self.first_matched = items.first().is_some_and(|i| i.matched);
        self.tail_matched = items.last().is_some_and(|i| i.matched);
        self.max_lanes = rows
            .iter()
            .map(|row| i32::from(row.width))
            .max()
            .unwrap_or(1)
            .max(1);
        // Written before the splice churns `rows` into the same shape.
        self.replace_marks(rows);
        self.drawn_again_from_set_aside();
        // A pass landed, as in `finish_walk`.
        self.pinned_oid = None;
        self.splice_notified(items);
        debug_assert_eq!(self.marks.len(), self.rows.len());
        let loaded = self.rows.len() as i32;
        self.settle_footer(loaded, elapsed_ms, walked, truncated);
        // Only a replacement zeroes these: one message has no first chunk
        // to time, and it answers whatever failed last.
        self.first_chunk_timed = true;
        self.error = String::new();
        self.failed = false;
        tracing::info!(
            total = self.row_total,
            elapsed_ms,
            truncated,
            "graph replaced in place"
        );
    }

    /// A stream could not draw this graph, so the rows that arrived are
    /// not all of them. `message` is git's words, or empty for a walk that
    /// ended with no answer at all (`session::pass_watch::PassWatch`) —
    /// `failed` without `error`.
    fn fail_walk(&mut self, generation: u64, message: String) {
        if generation == self.generation {
            self.loading = false;
            self.growing = false;
            self.error = message;
            self.failed = true;
        }
    }

    /// Replaces the whole list in place: unchanged rows stay untouched,
    /// contiguous runs of changed rows emit one ranged dataChanged, and
    /// only the length delta inserts or removes rows. The view keeps
    /// its scroll position and a list with rows in it throughout.
    #[expect(unsafe_code)]
    pub(super) fn splice_notified(&mut self, new_rows: Vec<GraphRowItem>) {
        let old_len = self.rows.len();
        let new_len = new_rows.len();
        let common = old_len.min(new_len);
        let mut head = new_rows;
        let extra = head.split_off(common);

        // In-place writes first (no Qt runs between here and the
        // notifications below — everything happens inside one slot).
        let mut ranges = Vec::new();
        for (i, item) in head.into_iter().enumerate() {
            if self.rows[i] != item {
                self.rows[i] = item;
                push_run(&mut ranges, i);
            }
        }

        if old_len > new_len {
            if let Some(proxy) = self.try_get_rust_proxy_ptr() {
                // SAFETY: as in `models::notify` — the registry's pointer
                // for this value's attached QObject, which outlives the
                // slot (main thread), and only ever shared.
                unsafe { &*proxy }.base_begin_remove_rows(
                    &mut *self,
                    &qtbridge::qtbridge_type_lib::QModelIndex::default(),
                    new_len as i32,
                    old_len as i32 - 1,
                );
                self.rows.truncate(new_len);
                // SAFETY: see above.
                unsafe { &*proxy }.base_end_remove_rows(&mut *self);
            } else {
                self.rows.truncate(new_len);
            }
        }

        self.notify_runs(ranges);

        if !extra.is_empty() {
            self.extend_notified(extra);
        }
    }

    /// What the footer says once a walk has stopped: the counts, the time,
    /// and — only where the walk was cut short — the lanes running off the
    /// last row. The generation check stays with the caller, and so does
    /// what only a replacement resets.
    pub(super) fn settle_footer(
        &mut self,
        row_total: i32,
        elapsed_ms: u64,
        walked: u32,
        truncated: bool,
    ) {
        self.loading = false;
        // Any settled walk answers a press that was out: the one it asked
        // for, or the pass that overtook it on the widened window.
        self.growing = false;
        self.total_ms = Some(elapsed_ms);
        self.row_total = row_total;
        self.walked_total = walked as i32;
        self.truncated = truncated;
        self.finish_count += 1;
        // Read off the rows: only they say which of the overtaking passes
        // is on screen. By whose the row is, not by its being uncommitted —
        // another worktree's row is too, and a pass that put one first would
        // read as up to date while one read behind.
        self.wip_row = self.row_by_key(&RowKey::Here).is_some();
        // Asked here, so a window the settings widen moves the step.
        // Written only where the session answered: a walk that settled
        // just before its tab closed drains with no session, and a 0 would
        // offer `Load 0 more commits`.
        if truncated
            && let Some(step) = crate::hub::from_session(self.tab_id, |s| s.log_window_step())
        {
            self.window_step = i32::try_from(step).unwrap_or(i32::MAX);
        }
        self.tail_geometry = if truncated {
            self.rows
                .last()
                .map(|r| crate::encode::tail_lanes(&r.geometry))
                .unwrap_or_default()
        } else {
            crate::encode::Lanes::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use platitude_core::Oid;
    use platitude_core::session::{Carried, CommitNode, LogRow, RowNode, Whose};

    use super::super::{GraphModel, RowKey};

    fn row(node: RowNode) -> LogRow {
        LogRow {
            row: 0,
            node_lane: 0,
            node_color: 0,
            width: 1,
            segments: Vec::new(),
            node,
        }
    }

    fn oid() -> Oid {
        Oid::from_hex_str(&"a1".repeat(20)).unwrap()
    }

    fn commit() -> LogRow {
        row(RowNode::Commit(CommitNode {
            oid: oid(),
            short_sha: String::new(),
            author: String::new(),
            author_email: String::new(),
            co_authors: Vec::new(),
            time: 0,
            subject: String::new(),
            body: String::new(),
            labels: Vec::new(),
            stash_ref: String::new(),
            published: false,
            parents: Box::default(),
            provisional: false,
        }))
    }

    fn here() -> LogRow {
        row(RowNode::Worktree(Whose::Here))
    }

    fn other(path: &str) -> LogRow {
        row(RowNode::Worktree(Whose::Other(Carried {
            name: "seat".into(),
            path: path.into(),
            head: oid(),
            kinds: platitude_core::status::Kinds::default(),
            main: false,
        })))
    }

    /// Settles one pass over `rows`, marked as a walk marks them.
    fn pass(model: &mut GraphModel, rows: &[LogRow]) {
        let avatars = crate::hub::AvatarUrls::default();
        let pr = std::collections::HashSet::new();
        model.clear_marks();
        model.rows = rows
            .iter()
            .map(|row| super::super::to_row_item(row, &avatars, &pr))
            .collect();
        model.extend_marks(rows);
        let total = rows.len();
        model.settle_footer(
            i32::try_from(total).unwrap_or_default(),
            0,
            u32::try_from(total).unwrap_or_default(),
            false,
        );
    }

    /// A landing on this window's uncommitted work waits for the pass that
    /// carries its row. A pass that beat the first status carries the
    /// neighbours' rows and not ours; read as "a row of uncommitted work on
    /// top", it would let the landings (`RepoPage.trySelectDefault`,
    /// `RepoPage.tryPendingWipSelect`) take another worktree's row.
    #[test]
    fn a_pass_that_beat_the_status_carries_no_row_this_window_can_land_on() {
        let mut model = GraphModel::default();

        // The walk, ahead of this window's first status: the other
        // worktrees have rows and we have none.
        pass(&mut model, &[other("/a"), other("/b"), commit()]);
        assert!(!model.wip_row, "another worktree's row stood in for ours");
        assert_eq!(model.key_of(0), Some(RowKey::Other("/a".into())));

        // The status lands and asks for the walk again. Ours is prepended,
        // and the other worktrees' rows are still there under it.
        pass(&mut model, &[here(), other("/a"), other("/b"), commit()]);
        assert!(model.wip_row, "the pass that carries our row was refused");
        assert_eq!(model.row_by_key(&RowKey::Here), Some(0));
        assert_eq!(model.row_by_key(&RowKey::Other("/b".into())), Some(2));
        assert_eq!(model.row_by_key(&RowKey::Commit(oid())), Some(3));

        // And a tree gone clean takes ours away while theirs stand.
        pass(&mut model, &[other("/a"), commit()]);
        assert!(!model.wip_row, "ours was reported over a clean tree");
        assert_eq!(model.row_by_key(&RowKey::Here), None);
    }

    /// A row of uncommitted work names no commit: it is in no index, so no
    /// id finds it, and the rows' ids leave it empty.
    #[test]
    fn a_row_of_uncommitted_work_is_found_by_whose_it_is_alone() {
        let mut model = GraphModel::default();
        pass(&mut model, &[here(), other("/a"), commit()]);
        assert_eq!(model.index.len(), 1, "only the commit is indexed");
        assert!(model.rows[0].oid_hex.is_empty() && model.rows[1].oid_hex.is_empty());
        assert_eq!(model.key_of(1), Some(RowKey::Other("/a".into())));
        assert_eq!(model.key_of(3), None, "past the rows");
    }
}
