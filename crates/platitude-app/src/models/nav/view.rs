use std::ops::RangeInclusive;

use super::*;
use crate::models::notify::Edit;
use platitude_core::offers::RefKind;
use platitude_core::remote::{Owning, RemoteBranch, TrackedBranch};

impl NavSectionModel {
    /// Shapes the arrived rows into the ones on screen — indented, folded,
    /// filtered — and finds the current entry among them.
    pub(super) fn arrange(&mut self) {
        let needle = self.filter.to_lowercase();
        // Filtered branches stand flat by whole name; remotes sit under a
        // remote row either way (`build_remote_groups`).
        self.tree_named = match self.section.as_str() {
            "remotes" => true,
            "branches" => needle.is_empty(),
            _ => false,
        };
        self.arranged = if needle.is_empty() {
            match self.section.as_str() {
                "branches" => Some(self.build_tree()),
                "remotes" => Some(self.with_branchless_remotes(self.build_tree(), &needle)),
                // Every bucket run is held; this list shows its own `run`,
                // or all of them where none is named (tests). Trees are
                // built per run (`file_tree_into`).
                "files" => {
                    let mut out = Vec::new();
                    let mut at = 0;
                    while at < self.all.len() {
                        let run = self.run_of(at);
                        let mut end = at + 1;
                        while end < self.all.len() && self.run_of(end) == run {
                            end += 1;
                        }
                        if self.run.is_none() || run == self.run {
                            if self.tree_view {
                                let group = run.map_or("", crate::encode::Run::word);
                                self.file_tree_into(at..end, group, &mut out);
                            } else {
                                out.extend((at..end).map(|at| Arranged::At {
                                    at: at as u32,
                                    depth: 0,
                                    from: 0,
                                }));
                            }
                        }
                        at = end;
                    }
                    Some(out)
                }
                // Read straight from the source unless a row is hidden.
                _ if self.hidden.is_empty() => None,
                _ => Some(
                    (0..self.all.len())
                        .filter(|at| !self.hidden_at(*at))
                        .map(|at| Arranged::At {
                            at: at as u32,
                            depth: 0,
                            from: 0,
                        })
                        .collect(),
                ),
            }
        } else if self.section == "remotes" {
            Some(self.with_branchless_remotes(self.build_remote_groups(&needle), &needle))
        } else {
            // Filtering shows flat full names (folders would hide context).
            Some(
                (0..self.all.len())
                    .filter(|at| self.in_run(*at))
                    .filter(|at| !self.hidden_at(*at))
                    .filter(|at| {
                        self.all
                            .entry(*at)
                            .is_some_and(|of| of.name().to_lowercase().contains(&needle))
                    })
                    .map(|at| Arranged::At {
                        at: at as u32,
                        depth: 0,
                        from: 0,
                    })
                    .collect(),
            )
        };
        self.place_head();
        self.shown_total = self.shown_rows() as i32;
        // The band's count: hidden rows come off it, filtered rows do not
        // (デザイン規約 §消す操作は先に画面から消す).
        self.total = (self.all.len() - self.all.named_count(&self.hidden)) as i32;
        self.holds = self.total + self.branchless_remotes().len() as i32;
        // The bucket heading's number, cut to the run here as the list is,
        // so the two cannot read `Bucket::run` two ways. 0 without a run:
        // the property is only the heading's.
        self.run_files = if self.run.is_none() {
            0
        } else {
            (0..self.all.len())
                .filter(|at| self.in_run(*at) && !self.hidden_at(*at))
                .count() as i32
        };
    }

    /// Finds the current entry among the rows on show and settles its
    /// stand-in (`HeadPinRow`): its row, the folded row holding it, and
    /// the column and name it takes — the closed folder's column, named
    /// from that folder down; the whole name under a filter (why: the
    /// header of `HeadPinRow.qml`).
    fn place_head(&mut self) {
        let head = (0..self.shown_rows()).find(|at| {
            self.row_at(*at).is_some_and(|row| {
                self.field(row, Role::IsHead).flag() && !self.field(row, Role::Folder).flag()
            })
        });
        self.head_row = head.map_or(-1, |row| row as i32);
        self.head_under_row = if head.is_none() {
            self.folded_over_head()
        } else {
            -1
        };
        let (under_depth, under_cut) = match usize::try_from(self.head_under_row)
            .ok()
            .and_then(|at| self.row_at(at))
        {
            Some(row) => (
                self.field(row, Role::Depth).number(),
                self.field(row, Role::Full)
                    .as_str()
                    .rfind('/')
                    .map_or(0, |at| at + 1),
            ),
            None => (0, 0),
        };
        let depth = match head.and_then(|at| self.row_at(at)) {
            Some(row) => self.field(row, Role::Depth).number(),
            None => under_depth,
        };
        let shown = self
            .head_name
            .get(under_cut..)
            .unwrap_or(&self.head_name)
            .to_string();
        self.head_depth = depth;
        self.head_shown = shown;
    }

    /// The shown row of the closed folder hiding the current branch, or
    /// -1. Only the outermost closed folder is emitted (`build_tree`), so
    /// the folded row whose key prefixes the name is it. A filter
    /// flattens the tree, so it answers -1.
    fn folded_over_head(&self) -> i32 {
        if self.head_name.is_empty() || !self.filter.is_empty() {
            return -1;
        }
        (0..self.shown_rows())
            .find(|at| {
                self.row_at(*at).is_some_and(|row| {
                    self.field(row, Role::Folder).flag()
                        && self.field(row, Role::Change).as_str() == FOLDED
                        && self
                            .head_name
                            .starts_with(&format!("{}/", self.field(row, Role::Full).as_str()))
                })
            })
            .map_or(-1, |at| at as i32)
    }

    /// Whether this source row is one the page is already showing as gone
    /// (`Source::is_named`).
    pub(super) fn hidden_at(&self, at: usize) -> bool {
        !self.hidden.is_empty() && self.all.is_named(at, &self.hidden)
    }

    /// Whether a source row belongs to the run this list shows (every row
    /// where no run was named).
    fn in_run(&self, at: usize) -> bool {
        self.run.is_none() || self.run_of(at) == self.run
    }

    /// The memory report's name for this list — one per worktree run, so
    /// three lists do not read as one that grew.
    fn named(&self) -> String {
        match self.run {
            None => self.section.clone(),
            Some(run) => format!("{}-{}", self.section, run.word()),
        }
    }

    /// Re-arranges, and tells the view only the rows that went, came or
    /// changed (`tell_rows`) — not a model reset, under which Qt destroys
    /// every delegate and sends the view back to the top
    /// (`QQuickItemView::modelUpdated` → `regenerate`): the row under the
    /// hand, the tip it put out and the place the reader scrolled to would
    /// all go with a read that moved one row elsewhere
    /// (デザイン規約 §hover のツールチップ「外乱では閉じない」).
    pub(super) fn reshape(&mut self) {
        let before = std::mem::take(&mut self.shown_keys);
        self.arrange();
        let after: Vec<u64> = (0..self.shown_rows()).map(|at| self.row_key(at)).collect();
        self.tell_rows(&before, &after);
        self.shown_keys = after;
    }

    /// What a row is across reads, whatever it shows: the ref, the file in
    /// its bucket, the worktree's path, the folder — and a stash's commit,
    /// since its selector moves down with every stash pushed over it.
    fn row_key(&self, at: usize) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut key = std::collections::hash_map::DefaultHasher::new();
        match self.row_at(at) {
            Some(Row::Made(item)) => (0u8, &item.full, &item.bucket).hash(&mut key),
            Some(Row::Shown { of, .. }) => match of {
                Entry::Local(branch) => (1u8, &branch.short).hash(&mut key),
                Entry::Remote(branch) => (2u8, &branch.short).hash(&mut key),
                Entry::Tag(tag) => (3u8, &tag.short).hash(&mut key),
                Entry::Stash(stash) => (4u8, stash.oid.to_hex()).hash(&mut key),
                Entry::Worktree { entry, .. } => (5u8, &entry.path).hash(&mut key),
                Entry::File { item, bucket } => (6u8, bucket as u8, item.path()).hash(&mut key),
            },
            None => {}
        }
        key.finish()
    }

    /// Tells the view how the rows `before` became the rows now arranged:
    /// the runs that went (from the foot up, so the places above stay
    /// true), the runs that came (from the head down), and a `dataChanged`
    /// over the rows that stayed — whose fields may have moved (counts, a
    /// mark). Between the steps `rowCount` and `data` answer the rows as Qt
    /// holds them (`transit`).
    fn tell_rows(&mut self, before: &[u64], after: &[u64]) {
        // A model with no QObject attached (the tests) has no view to tell.
        if qtbridge::QObjectHolder::try_get_rust_proxy_ptr(self).is_none() {
            return;
        }
        let edit = edit_between(before, after);
        let root = QModelIndex::default();
        self.transit = Some(held_before(before.len(), &edit));
        // No list told here nears i32::MAX rows.
        let place = |at: usize| i32::try_from(at).unwrap_or(i32::MAX);
        for run in edit.gone.iter().rev() {
            self.begin_remove_rows(&root, place(*run.start()), place(*run.end()));
            if let Some(held) = self.transit.as_mut() {
                held_without(held, run);
            }
            self.end_remove_rows();
        }
        for run in &edit.come {
            self.begin_insert_rows(&root, place(*run.start()), place(*run.end()));
            if let Some(held) = self.transit.as_mut() {
                held_with(held, run);
            }
            self.end_insert_rows();
        }
        self.transit = None;
        let mut stayed = Vec::new();
        for &(_, now) in &edit.kept {
            push_run(&mut stayed, now);
        }
        for run in stayed {
            let top = self.create_index(place(*run.start()), 0, 0);
            let foot = self.create_index(place(*run.end()), 0, 0);
            self.data_changed(&top, &foot);
        }
    }

    pub(super) fn shown_rows(&self) -> usize {
        if let Some(held) = &self.transit {
            return held.len();
        }
        match &self.arranged {
            Some(arranged) => arranged.len(),
            None => self.all.len(),
        }
    }

    pub(super) fn row_at(&self, at: usize) -> Option<Row<'_>> {
        let at = match &self.transit {
            Some(held) => (*held.get(at)?)? as usize,
            None => at,
        };
        match &self.arranged {
            Some(arranged) => self.read_arranged(arranged.get(at)?),
            None => Some(Row::Shown {
                of: self.all.entry(at)?,
                depth: 0,
                from: 0,
            }),
        }
    }

    /// One arranged row as the view reads it — the list on screen's, or a
    /// tree arranged for somebody else (`card`).
    pub(super) fn read_arranged<'a>(&'a self, arranged: &'a Arranged) -> Option<Row<'a>> {
        match arranged {
            Arranged::At { at, depth, from } => Some(Row::Shown {
                of: self.all.entry(*at as usize)?,
                depth: *depth,
                from: *from as usize,
            }),
            Arranged::Made(item) => Some(Row::Made(item)),
        }
    }

    pub(super) fn shown_name(of: Entry<'_>, from: usize) -> &str {
        let whole = of.name();
        whole.get(from..).unwrap_or(whole)
    }

    /// The local branch a press on the row `full` of `kind` lands on
    /// (`RowReach::local`): a branch row's own, none for a row of any other
    /// kind than the two that name a branch.
    ///
    /// A remote row lands on the local branch git names for it
    /// (`remote::Owners::local_of`): the name past the remote that fetches
    /// into it — the one `git switch <branch>` guesses it for —, or, under
    /// another name and on a reading no one remote owns, past the first
    /// segment. Empty where nothing is left past it.
    pub(super) fn landing_of(&self, kind: &str, full: &str) -> String {
        match RefKind::from_word(kind) {
            Some(RefKind::Remote) => {
                let Source::Remotes(snapshot) = &self.all else {
                    return String::new();
                };
                snapshot.owners.local_of(full).unwrap_or_default()
            }
            Some(RefKind::Branch) => full.to_string(),
            _ => String::new(),
        }
    }

    /// Whose the reading the row `full` of `kind` reaches over there is,
    /// as this section's snapshot reads it (`remote::Owners::owning`): a
    /// remote row's own, asked of the remotes section; a local branch's
    /// upstream, asked of the branches section — [`Owning::Branch`], which
    /// greys nothing, where that upstream is a branch here or there is
    /// none. No one's on any other kind and section.
    pub(super) fn owning_of(&self, kind: &str, full: &str) -> Owning {
        if let Some((owners, reading)) = self.over_there(kind, full) {
            return owners.owning(reading);
        }
        match (&self.all, RefKind::from_word(kind)) {
            (Source::Locals(_), Some(RefKind::Branch)) => Owning::Branch,
            _ => Owning::Nobody,
        }
    }

    /// The remotes whose refspecs fetch into the reading the row `full` of
    /// `kind` reaches over there, read as [`Self::owning_of`] reads whose
    /// it is; none on any other kind and section.
    pub(super) fn fetchers_of(&self, kind: &str, full: &str) -> Vec<&str> {
        self.over_there(kind, full)
            .map(|(owners, reading)| owners.fetchers(reading))
            .unwrap_or_default()
    }

    /// The ref over there the reading the row `full` of `kind` reaches is
    /// fetched from, on its one remote (`remote::Owner::from`), read as
    /// [`Self::owning_of`] reads whose it is; none where no one remote
    /// fetches into it.
    pub(super) fn fetched_from_of(&self, kind: &str, full: &str) -> Option<String> {
        let (owners, reading) = self.over_there(kind, full)?;
        owners.of(reading).map(|owner| owner.from)
    }

    /// The reading the row `full` of `kind` reaches over there, with the
    /// owners this section reads it against: a remote row's own on the
    /// remotes section, a local branch's upstream on the branches section.
    fn over_there<'s: 'r, 'f: 'r, 'r>(
        &'s self,
        kind: &str,
        full: &'f str,
    ) -> Option<(&'s platitude_core::remote::Owners, &'r str)> {
        match (&self.all, RefKind::from_word(kind)?) {
            (Source::Remotes(snapshot), RefKind::Remote) => Some((&snapshot.owners, full)),
            (Source::Locals(snapshot), RefKind::Branch) => {
                Some((&snapshot.owners, self.upstream_reading(full)?))
            }
            _ => None,
        }
    }

    /// The remote reading the local branch `name` is measured against
    /// (`BranchItem::upstream_named`); none where it is measured against a
    /// branch here or against nothing.
    fn upstream_reading(&self, name: &str) -> Option<&str> {
        self.all
            .branch_named(name)
            .filter(|branch| !branch.upstream_here)
            .map(platitude_core::session::BranchItem::upstream_named)
            .filter(|upstream| !upstream.is_empty())
    }

    /// The row `full` (`origin/main`) as the writes read it
    /// (`TrackedBranch::listed`), by the owners this section's snapshot
    /// holds; `None` where no one remote owns it.
    fn tracked(&self, full: &str) -> Option<TrackedBranch> {
        TrackedBranch::listed(full, self.all.owners()?)
    }

    /// The branch over there the row `full` mirrors — contract on the
    /// `remote_branch_of` slot. A row no one remote owns, and a name no
    /// slash divides, are all branch, on no remote (`remote` empty): the
    /// shape a rename box is typed in.
    pub(super) fn far_side_of(&self, full: String) -> RemoteBranch {
        match self.tracked(&full) {
            Some(row) => row.far().clone(),
            None => RemoteBranch {
                remote: String::new(),
                branch: full,
            },
        }
    }

    /// Where branch `name` goes or is measured by the opening of the question
    /// that asks it — contract on the `question_opens_on` slot.
    pub(super) fn place_first_asked(
        &self,
        upstream: &str,
        fallback: String,
        name: String,
    ) -> RemoteBranch {
        match self.tracked(upstream) {
            Some(row) => row.far().clone(),
            None => RemoteBranch {
                remote: fallback,
                branch: name,
            },
        }
    }

    /// The name a branch called `name` is listed under on the remote the
    /// row `full` is on (`TrackedBranch::beside`) — contract on the
    /// `remote_ref_beside` slot; empty where no one remote owns `full`.
    pub(super) fn listed_beside(&self, full: &str, name: &str) -> String {
        self.tracked(full)
            .map(|row| row.beside(name).to_string())
            .unwrap_or_default()
    }

    /// The name branch `name` goes by on `remote`, for its page there
    /// (`web_link::branch_name_on`) — contract on the `github_branch_name`
    /// slot: the measured remote branch — the row itself (`kind` `remote`),
    /// or a local branch's upstream — read as the writes read it.
    pub(super) fn branch_name_on(
        &self,
        kind: &str,
        name: &str,
        upstream: &str,
        remote: &str,
    ) -> String {
        let remote_row = RefKind::from_word(kind) == Some(RefKind::Remote);
        let measured = if remote_row { name } else { upstream };
        let far = self
            .all
            .owners()
            .and_then(|owners| owners.branch_of(measured));
        let cut = far
            .as_ref()
            .map(|far| (far.remote.as_str(), far.branch.as_str()));
        let own = if remote_row {
            cut.map_or("", |(_, branch)| branch)
        } else {
            name
        };
        platitude_core::web_link::branch_name_on(own, cut, remote).to_string()
    }

    /// What the row identified by one field answers for another, over the
    /// whole source (filters and folds hide nothing) and undented (a name
    /// from outside is the whole one).
    pub(super) fn told(&self, known: Role, text: &str, wanted: Role) -> String {
        (0..self.all.len())
            .filter_map(|at| self.all.entry(at))
            .map(|of| Row::Shown {
                of,
                depth: 0,
                from: 0,
            })
            .find(|row| self.field(*row, known).as_str() == text)
            .map(|row| self.field(row, wanted).as_str().to_string())
            .unwrap_or_default()
    }

    /// The worktree a stopped rebase or bisect holds `branch` in, this
    /// window's own among them (contract on the `held_by_operation` slot):
    /// git turns that branch's rename down from any worktree.
    pub(super) fn held_by_operation_of(&self, branch: &str) -> Option<super::HeldMark> {
        if branch.is_empty() || self.section != "worktrees" {
            return None;
        }
        (0..self.all.len())
            .filter_map(|at| self.all.entry(at))
            .find_map(|of| {
                let Entry::Worktree { entry, .. } = of else {
                    return None;
                };
                let by = entry.kept.as_ref().filter(|kept| kept.branch == branch)?.by;
                let row = Row::Shown {
                    of,
                    depth: 0,
                    from: 0,
                };
                Some(super::HeldMark {
                    by: by.as_str().to_string(),
                    path: entry.path.clone(),
                    here: self.field(row, Role::IsHead).flag(),
                })
            })
    }

    /// The path of the other worktree holding `branch` (contract on
    /// the `worktree_holding` slot). Not `told`: two fields decide it — the
    /// row's branch, and not being this window's own worktree. A rebase or
    /// bisect standing in a worktree holds its branch too, listed
    /// detached (`WorktreeEntry::kept`).
    pub(super) fn worktree_with(&self, branch: &str) -> String {
        self.worktree_having(branch, false)
    }

    /// The path of this window's own worktree where it has `branch` out —
    /// HEAD on it, or a rebase or bisect standing here keeping it —; empty
    /// otherwise. The worktree a branch's WORKTREE card stands on when no
    /// other has it out, as its WORKTREES row's does.
    pub(super) fn worktree_here_with(&self, branch: &str) -> String {
        self.worktree_having(branch, true)
    }

    /// The path of the worktree that has `branch` out, this window's own
    /// (`here`) or another.
    fn worktree_having(&self, branch: &str, here: bool) -> String {
        if branch.is_empty() || self.section != "worktrees" {
            return String::new();
        }
        (0..self.all.len())
            .filter_map(|at| self.all.entry(at))
            .find_map(|of| {
                let held = matches!(of, Entry::Worktree { entry, .. }
                    if entry.kept.as_ref().is_some_and(|kept| kept.branch == branch));
                let row = Row::Shown {
                    of,
                    depth: 0,
                    from: 0,
                };
                ((held || self.field(row, Role::Bucket).as_str() == branch)
                    && self.field(row, Role::IsHead).flag() == here)
                    .then(|| self.field(row, Role::Full).as_str().to_string())
            })
            .unwrap_or_default()
    }

    /// Where a renamed file came from (contract on the `orig_of` slot).
    /// Not `told`, which takes the path's first row whatever it holds.
    pub(super) fn orig_path_of(&self, path: &str) -> String {
        (0..self.all.len())
            .filter_map(|at| self.all.entry(at))
            .map(|of| Row::Shown {
                of,
                depth: 0,
                from: 0,
            })
            .filter(|row| self.field(*row, Role::Full).as_str() == path)
            .map(|row| self.field(row, Role::OrigPath).as_str().to_string())
            .find(|orig| !orig.is_empty())
            .unwrap_or_default()
    }

    /// Which row on show a ref sits on, by the name git knows it by; -1
    /// when none. Reads the rows on show, unlike `told` — this answers
    /// where to scroll. Rows are keyed as `NavList.keyOf` keys them: the
    /// full name, else the shown one.
    pub(super) fn row_of(&self, name: &str) -> i32 {
        (0..self.shown_rows())
            .find(|at| {
                self.row_at(*at).is_some_and(|row| {
                    let full = self.field(row, Role::Full);
                    if full.as_str().is_empty() {
                        self.field(row, Role::Name).as_str() == name
                    } else {
                        full.as_str() == name
                    }
                })
            })
            .map_or(-1, |at| at as i32)
    }

    /// What one row on screen shows for one role (empty out of range).
    pub(super) fn shows(&self, row: i32, role: Role) -> String {
        usize::try_from(row)
            .ok()
            .and_then(|at| self.row_at(at))
            .map(|row| self.field(row, role).as_str().to_string())
            .unwrap_or_default()
    }

    /// The display run a source row sits in (`Bucket::run`); none for
    /// non-file rows.
    fn run_of(&self, at: usize) -> Option<crate::encode::Run> {
        match self.all.entry(at) {
            Some(Entry::File { bucket, .. }) => Some(bucket.run()),
            _ => None,
        }
    }

    /// Points the section at what just arrived, and answers whether its
    /// rows moved. Polls republish unchanged data, and a reset rebuilds
    /// every delegate and scrolls the list back, so each section compares
    /// its own entries.
    ///
    /// The comparison is the entries' whole `PartialEq`: a value a row
    /// draws (the ahead / behind counts) that is left out of it moves
    /// nothing here, and the row keeps its old picture after a fetch.
    /// Compared as they arrive, before any row is built — rows built to be
    /// compared would be allocated only to be dropped. The new source is
    /// kept even when nothing moved: holding the old `Arc` would keep two
    /// snapshots of the same content alive.
    pub(super) fn take(&mut self, arrived: Source) -> bool {
        let moved = match (&self.all, &arrived) {
            (Source::Locals(held), Source::Locals(fresh)) => held.locals != fresh.locals,
            (Source::Remotes(held), Source::Remotes(fresh)) => held.remotes != fresh.remotes,
            (Source::Tags(held), Source::Tags(fresh)) => held.tags != fresh.tags,
            (Source::Stashes(held), Source::Stashes(fresh)) => held != fresh,
            (
                Source::Worktrees {
                    list: held,
                    current: was,
                },
                Source::Worktrees {
                    list: fresh,
                    current,
                },
            ) => held != fresh || was != current,
            (Source::Files { status: held, .. }, Source::Files { status: fresh, .. }) => {
                held.items != fresh.items
            }
            _ => true,
        };
        self.all = arrived;
        moved
    }

    /// Two lines on purpose: an empty `arranged` shows the view reading
    /// the source directly, which one number would hide.
    pub(super) fn note_footprint(&self) {
        crate::harness::memprobe::note_bytes(
            &format!("nav-{}-all", self.named()),
            self.tab_id,
            platitude_core::mem::Footprint::heap_bytes(&self.all),
            self.all.len(),
        );
        crate::harness::memprobe::note_bytes(
            &format!("nav-{}-arranged", self.named()),
            self.tab_id,
            self.arranged
                .as_ref()
                .map_or(0, platitude_core::mem::Footprint::heap_bytes),
            self.arranged.as_ref().map_or(0, Vec::len),
        );
    }
}

/// The rows as Qt holds them as `edit` starts to be told (`transit`): the
/// rows before, each one that stays pointing at its place in the new
/// arrangement, `None` for one on its way out.
pub(super) fn held_before(before: usize, edit: &Edit) -> Vec<Option<u32>> {
    let mut held = vec![None; before];
    for &(was, now) in &edit.kept {
        // A list of `u32::MAX` rows is far outside the memory budget.
        held[was] = u32::try_from(now).ok();
    }
    held
}

/// …once the run `gone` (places before) went.
pub(super) fn held_without(held: &mut Vec<Option<u32>>, gone: &RangeInclusive<usize>) {
    held.drain(gone.clone());
}

/// …once the run `come` (places after) came: rows of the new arrangement,
/// each at its own place — the runs above it have gone and come already.
pub(super) fn held_with(held: &mut Vec<Option<u32>>, come: &RangeInclusive<usize>) {
    held.splice(
        *come.start()..*come.start(),
        come.clone().map(|at| u32::try_from(at).ok()),
    );
}
