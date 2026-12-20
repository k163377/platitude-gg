//! One section's feeds, drained into the rows and properties QML reads.
//! A list is wired to exactly one of them (`attach`); the rest stay empty.

use super::*;

impl NavSectionModel {
    pub(super) fn drain(&mut self) {
        // Every push queues its own `drain`, so a call can find the queue
        // already emptied by the one before.
        let mut arrived = false;
        // Refs published at all, as against moved (`refs_settled`).
        let mut settled = false;
        let mut moved = false;
        if let Some(feed) = self.refs_feed.clone() {
            let mut head_moved = false;
            // A snapshot and the HEAD report can land in one drain; the
            // stand-in's marks are settled once both are in.
            for msg in feed.drain() {
                match msg {
                    RefsMsg::Snapshot { snapshot, looked } => {
                        settled = true;
                        // Said as this list applies it, with the read's
                        // stamp: a listing that saw a write's result has
                        // to be told from one already in flight, and the
                        // two arrive on separate feeds in no fixed order
                        // (`ops::StandIn`).
                        crate::hub::listing_applied(self.tab_id, &self.section, looked);
                        // The first snapshot is news even when empty: the
                        // default selection waits on `refsLoaded`.
                        arrived |= !self.refs_loaded;
                        self.refs_loaded = true;
                        let fresh = !self
                            .last_refs
                            .as_ref()
                            .is_some_and(|last| Arc::ptr_eq(last, &snapshot));
                        if fresh {
                            moved = true;
                            self.refs_revision = self.refs_revision.wrapping_add(1);
                            self.last_refs = Some(Arc::clone(&snapshot));
                            // What a row's push sends by
                            // (`hub::branch_push_spec`).
                            crate::hub::refs_drawn(self.tab_id, &self.section, &snapshot);
                            arrived |= self.take(match self.section.as_str() {
                                "branches" => Source::Locals(snapshot),
                                "remotes" => Source::Remotes(snapshot),
                                _ => Source::Tags(snapshot),
                            });
                        }
                    }
                    // Only the branches section is handed this
                    // (`hub::sink`).
                    RefsMsg::Head(head) => {
                        let oid = crate::encode::oid_text(head.oid);
                        if self.head_name != head.branch || self.head_oid != oid {
                            self.head_name = head.branch;
                            self.head_oid = oid;
                            head_moved = true;
                        }
                    }
                }
            }
            if head_moved || moved {
                // A moved HEAD highlights another row: a rearrangement
                // of its own.
                arrived |= self.settle_head_marks() || head_moved;
            }
        }
        arrived |= self.take_status_feed();
        if let Some(feed) = self.carried_feed.clone()
            && let Some(CarriedStatusMsg { at, name, status }) = feed.drain().pop()
        {
            // No line-ending marks: they are about what this window's
            // next `git add` would record, and it adds nothing over there
            // (デザイン規約 §改行コードの警告).
            let moved = self.carried_at != at || self.carried_name != name;
            self.carried_at = at;
            self.carried_name = name;
            arrived |= self.take(Source::whole_files(status)) || moved;
        }
        let (worktrees_arrived, worktrees_moved) = self.take_worktrees_feeds();
        arrived |= worktrees_moved;
        let mut stashes_arrived = false;
        if let Some(feed) = self.stash_feed.clone()
            && let Some(list) = feed.drain().pop()
        {
            stashes_arrived = true;
            // The same stamp, for the listing a dropped stash waits on
            // (see the refs above).
            crate::hub::listing_applied(self.tab_id, &self.section, list.looked);
            arrived |= self.take(Source::Stashes(list.entries));
        }
        // The session brings the rules to what it lists ahead of saying it,
        // a listing that moved nothing on screen included.
        let listed = settled || worktrees_arrived || stashes_arrived;
        let turned = self.hiding_feed.clone();
        if turned.is_some_and(|feed| !feed.drain().is_empty()) || listed {
            arrived |= self.take_hiding();
        }
        if arrived {
            self.show_arrival();
        }
        if settled {
            self.refs_settled();
        }
        if moved {
            self.refs_moved();
        }
        if worktrees_arrived {
            self.worktrees_settled();
        }
        if stashes_arrived {
            self.stashes_settled();
        }
        if crate::harness::memprobe::enabled() {
            self.note_footprint();
        }
    }

    /// Draws the rows by what the repository hides now (`hub::hiding`).
    /// Answers whether that moved.
    pub(super) fn take_hiding(&mut self) -> bool {
        let rules = crate::hub::hiding_of(self.tab_id);
        let moved = self.hiding != rules;
        self.hiding = rules;
        moved
    }

    /// The newest listing of the worktrees, and which of them would not open
    /// (`hub::refusals`) — brought to that listing, or as they stand at the
    /// word that one moved. Answers whether a listing came, and whether the
    /// rows moved.
    fn take_worktrees_feeds(&mut self) -> (bool, bool) {
        let listing = self.worktrees_feed.clone().and_then(|f| f.drain().pop());
        let listed = listing.is_some();
        let mut moved = false;
        if let Some(list) = listing {
            let current = crate::hub::from_session(self.tab_id, |s| s.workdir())
                .flatten()
                .map(|p| platitude_core::session::same_path_key(&p.to_string_lossy()))
                .unwrap_or_default();
            // The same stamp as the refs', for the listing a removed worktree
            // waits on.
            crate::hub::listing_applied(self.tab_id, &self.section, list.looked);
            let refusals = crate::hub::refusals_listed(self.tab_id, &list.entries);
            moved |= self.take_refusals(refusals);
            // A bare entry has no working tree to show.
            let list: Vec<_> = list.entries.into_iter().filter(|w| !w.bare).collect();
            moved |= self.settle_home_branch(&list, &current);
            moved |= self.take(Source::Worktrees { list, current });
        }
        let refused = self.refusals_feed.clone();
        if refused.is_some_and(|feed| !feed.drain().is_empty()) {
            moved |= self.take_refusals(crate::hub::refusals_of(self.tab_id));
        }
        (listed, moved)
    }

    /// Draws the rows by the worktrees that would not open (`hub::refusals`).
    /// Answers whether that moved.
    fn take_refusals(&mut self, refusals: crate::hub::Refusals) -> bool {
        let moved = self.refusals != refusals;
        self.refusals = refusals;
        moved
    }

    /// The newest status of this window's tree, for a bucket list: noted as
    /// this reader's drawing (`ops::StageAhead::drawn`) and put on screen.
    /// Answers whether the rows or their marks moved.
    fn take_status_feed(&mut self) -> bool {
        let Some(feed) = self.status_feed.clone() else {
            return false;
        };
        let Some(StatusMsg {
            status,
            eol_marks,
            looked,
            ..
        }) = feed.drain().pop()
        else {
            return false;
        };
        self.status_looked = looked;
        if let Some(reader) = crate::ops::Reader::of_run(self.run) {
            crate::hub::status_drawn(self.tab_id, reader, looked);
        }
        self.draw_status(status, eol_marks)
    }

    /// Puts `base` — a status as git reported it — on screen with the stage
    /// presses still out over it (`ops::StageAhead`), and answers whether
    /// the rows or their line-ending marks moved. The marks can move on their
    /// own: a line-ending answer arrives after the status it is about.
    fn draw_status(
        &mut self,
        base: Arc<platitude_core::status::WorktreeStatus>,
        marks: Arc<Vec<platitude_core::session::EolMark>>,
    ) -> bool {
        match crate::hub::status_picture(self.tab_id, self.status_looked, &base, &marks) {
            Some(picture) => {
                self.staged_from = Some(StatusBase {
                    status: base,
                    marks,
                });
                self.show_marks(Arc::new(picture.marks)) | self.take(Source::files(picture.status))
            }
            None => {
                self.staged_from = None;
                self.show_marks(marks) | self.take(Source::files(base))
            }
        }
    }

    /// Draws the status this list holds again with the stage presses as they
    /// stand now — a press moved rows, or an answer put them back
    /// (`restage`). Answers whether the rows moved; nothing for a list
    /// holding no status of this window's tree.
    pub(super) fn restage_files(&mut self) -> bool {
        if crate::ops::Reader::of_run(self.run).is_none() {
            return false;
        }
        if let Some(base) = self.staged_from.take() {
            return self.draw_status(base.status, base.marks);
        }
        // The rows on screen are the status itself, so that is the one to
        // draw the presses over; it moves aside only where they move a row.
        let Source::Files { status, .. } = &self.all else {
            return false;
        };
        let Some(picture) =
            crate::hub::status_picture(self.tab_id, self.status_looked, status, &self.eol_marks)
        else {
            return false;
        };
        let Source::Files { status, .. } = std::mem::take(&mut self.all) else {
            return false;
        };
        self.staged_from = Some(StatusBase {
            status,
            marks: Arc::clone(&self.eol_marks),
        });
        self.show_marks(Arc::new(picture.marks));
        self.take(Source::files(picture.status));
        true
    }

    /// Answers whether the marks moved.
    fn show_marks(&mut self, marks: Arc<Vec<platitude_core::session::EolMark>>) -> bool {
        let marked = self.eol_marks != marks;
        self.eol_marks = marks;
        marked
    }

    /// Lays out the rows a read brought, its moves said apart from the
    /// reader's (`rows_arriving` … `rows_arrived`). `total` is settled by
    /// the arrange — the one place that knows how many rows are shown as
    /// gone.
    pub(super) fn show_arrival(&mut self) {
        self.rows_arriving();
        self.reshape();
        self.changed();
        self.rows_arrived();
    }

    /// What the current branch's own row wears — the marks and the counts,
    /// read off the snapshot by name so the stand-in draws what its row
    /// draws. Nothing while the branch is not in the snapshot yet (a HEAD
    /// reported ahead of the first listing, or a branch made since).
    /// Answers whether any of them moved.
    ///
    /// Off the snapshot, not the arranged rows (`view::arrange`): a filter
    /// or a fold leaves the branch no row, which is exactly when the
    /// stand-in takes a seat of its own (`HeadPinRow.seated`).
    pub(super) fn settle_head_marks(&mut self) -> bool {
        let branch = if self.head_name.is_empty() {
            None
        } else {
            self.all.branch_named(&self.head_name)
        };
        let has_remote = branch.is_some_and(|b| b.has_remote);
        let has_pr = branch.is_some() && crate::encode::pr_set().contains(self.head_name.as_str());
        let counts = branch.map(|b| b.counts).unwrap_or_default();
        let gone = branch.map_or("", |b| b.upstream_gone.as_str());
        let changed = (has_remote, has_pr, counts, gone)
            != (
                self.head_has_remote,
                self.head_has_pr,
                self.head_counts,
                self.head_upstream_gone.as_str(),
            );
        self.head_has_remote = has_remote;
        self.head_has_pr = has_pr;
        self.head_counts = counts;
        self.head_upstream_gone = gone.to_string();
        changed
    }

    /// Settles `home_branch` off a worktree listing: the branch the
    /// repository's own worktree keeps, where that worktree is not
    /// `current` (this window's, spelled as `drain` spells it).
    /// Answers whether it moved.
    pub(super) fn settle_home_branch(
        &mut self,
        list: &[platitude_core::worktrees::WorktreeEntry],
        current: &str,
    ) -> bool {
        let home = list
            .iter()
            .find(|w| w.main && platitude_core::session::same_path_key(&w.path) != current)
            .and_then(|w| {
                w.branch
                    .clone()
                    .or_else(|| w.kept.as_ref().map(|kept| kept.branch.clone()))
            })
            .unwrap_or_default();
        let moved = self.home_branch != home;
        self.home_branch = home;
        moved
    }
}

#[cfg(test)]
mod tests;
