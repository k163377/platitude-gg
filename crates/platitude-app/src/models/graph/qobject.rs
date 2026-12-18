//! Everything QML sees of the graph: the properties it binds to and the
//! questions it asks of the loaded rows. What its feed hands it is
//! `drain`'s (`stream`).
//!
//! One `#[qobject]` block, and it cannot be split further
//! (structure.md「1 型 1 ファイルから動かせない」).

use super::*;

#[qobject(Base = QListModel, ConvertToCamelCase, NoQmlElement)]
impl GraphModel {
    qproperty!("loading", Member = loading, Notify = stats_changed);
    // Keys (`encode::Chip::key`) of chips shown as gone while git deletes
    // their refs (デザイン規約 §消す操作は先に画面から消す). Each list holds its
    // own, as the sidebar's sections do (`NavSectionModel::set_hidden`); the
    // rows keep the names until the walk after the delete lands.
    qproperty!("goneChips", Member = gone_chips, Notify = stats_changed);
    qproperty!("rowTotal", Member = row_total, Notify = stats_changed);
    qproperty!(
        "carriedRevision",
        Member = carried_revision,
        Notify = stats_changed
    );
    qproperty!("walkedTotal", Member = walked_total, Notify = stats_changed);
    qproperty!("maxLanes", Member = max_lanes, Notify = stats_changed);
    qproperty!("truncated", Member = truncated, Notify = stats_changed);
    // Properties for the reason `matchCount` is: a background refresh
    // moves them unasked (its landing takes the wait back off).
    qproperty!("windowStep", Member = window_step, Notify = stats_changed);
    qproperty!("growing", Member = growing, Notify = stats_changed);
    qproperty!("finishCount", Member = finish_count, Notify = stats_changed);
    qproperty!(
        "undrawnRevision",
        Member = undrawn_revision,
        Notify = stats_changed
    );
    qproperty!("wipRow", Member = wip_row, Notify = stats_changed);
    qproperty!("resetCount", Member = reset_count, Notify = stats_changed);
    // How many loaded rows the find bar's line is in. A property because a
    // background refresh re-marks the rows with nobody typing
    // (app-ui.md「QML バインディングはプロパティにしか反応しない」).
    qproperty!("matchCount", Member = match_count, Notify = stats_changed);
    // Properties for the reason `matchCount` is.
    qproperty!("searching", Member = searching, Notify = stats_changed);
    qproperty!(
        "shortOfAnOid",
        Member = short_of_an_oid,
        Notify = stats_changed
    );
    qproperty!(
        "firstMatched",
        Member = first_matched,
        Notify = stats_changed
    );
    // The three wire values through getters: a value QML wrote would not
    // reach Rust (encode::tests::wire_qml).
    qproperty!("tailGeometry", Read = tail_geometry, Notify = stats_changed);
    fn tail_geometry(&self) -> &crate::encode::Lanes {
        &self.tail_geometry
    }
    qproperty!("tailMatched", Member = tail_matched, Notify = stats_changed);
    // What the stand-in draws — properties for the reason `head.rs` gives.
    qproperty!("headRow", Member = head_row, Notify = stats_changed);
    qproperty!("headRowOid", Member = head_row_oid, Notify = stats_changed);
    qproperty!("headLabels", Read = head_labels, Notify = stats_changed);
    fn head_labels(&self) -> &crate::encode::Chips {
        &self.head_labels
    }
    qproperty!("headSubject", Member = head_subject, Notify = stats_changed);
    qproperty!("headColor", Member = head_color, Notify = stats_changed);
    qproperty!("headLane", Member = head_lane, Notify = stats_changed);
    qproperty!("headGeometry", Read = head_geometry, Notify = stats_changed);
    fn head_geometry(&self) -> &crate::encode::Lanes {
        &self.head_geometry
    }
    qproperty!("headAvatar", Member = head_avatar, Notify = stats_changed);
    qproperty!("headMatched", Member = head_matched, Notify = stats_changed);
    qproperty!(
        "headAvatarUrl",
        Member = head_avatar_url,
        Notify = stats_changed
    );
    qproperty!("error", Member = error, Notify = stats_changed);
    // One badge stands for both (`BandStateGroup.staleBadgeShown`).
    qproperty!("failed", Member = failed, Notify = stats_changed);
    qproperty!("stale", Member = stale, Notify = stats_changed);
    qproperty!("silent", Member = silent, Notify = stats_changed);
    // The discard log's picked entry on the graph (`provisional.rs`): whether
    // one is shown, the first and last of the rows it would bring back and
    // its old tip's row (-1 for none loaded), and the revision a delegate
    // reads beside `provisionalAt`.
    qproperty!(
        "provisionalOn",
        Member = provisional_on,
        Notify = stats_changed
    );
    qproperty!(
        "provisionalFirst",
        Member = provisional_first,
        Notify = stats_changed
    );
    qproperty!(
        "provisionalLast",
        Member = provisional_last,
        Notify = stats_changed
    );
    qproperty!(
        "provisionalTipRow",
        Member = provisional_tip_row,
        Notify = stats_changed
    );
    qproperty!(
        "provisionalRevision",
        Member = provisional_revision,
        Notify = stats_changed
    );
    // A walk that took the entry's tips has answered: a tip row still -1 is
    // past the window.
    qproperty!(
        "provisionalWalked",
        Member = provisional_walked,
        Notify = stats_changed
    );

    #[qsignal]
    pub(super) fn stats_changed(&mut self);

    /// Automation: polled by `PageSettled`; the model supplies the tab and current graph generation.
    /// Stands in every build, as fail_graph_pass does. The non-automation stub returns true without consulting the
    /// session: no harness reading is owed. A missing session also has no reads to await (`harness::settlement`).
    #[qslot]
    fn readings_settled(&self) -> bool {
        crate::harness::readings_settled(self.tab_id, self.generation)
    }

    /// Puts the discard log's picked entry on the graph: its parts' tips,
    /// the first the one it lands on, how each draws (`uncommitted` /
    /// `stash` / `commit` / `absent`), the commits only they reach, and where
    /// a copy on a base made for it draws — `<tip> <base> <commit>`, full
    /// hex (`DiscardModel.tipsAt` / `looksAt` / `lostAt` / `standsAt`).
    #[qslot]
    fn show_discard(
        &mut self,
        tips: Vec<String>,
        looks: Vec<String>,
        lost: Vec<String>,
        stands: Vec<String>,
    ) {
        self.show_provisional(tips, looks, lost, &stands);
    }

    /// Takes the entry off the graph.
    #[qslot]
    fn hide_discard(&mut self) {
        self.hide_provisional();
    }

    /// Whether the row is one the shown entry would bring back. Read beside
    /// `provisionalRevision`, for the reason `carriedAt` is read beside
    /// `carriedRevision`.
    #[qslot]
    fn provisional_at(&self, row: i32) -> bool {
        usize::try_from(row).is_ok_and(|row| self.provisional_row(row))
    }

    /// Whether the row is the shown entry's copy of thrown-away work, which
    /// draws as an uncommitted row does. Read beside `provisionalRevision`.
    #[qslot]
    fn provisional_wip_at(&self, row: i32) -> bool {
        usize::try_from(row).is_ok_and(|row| self.provisional_tip_drawn_as(row, "uncommitted"))
    }

    /// Whether the row is the shown entry's dropped stash, which draws as a
    /// stash does. Read beside `provisionalRevision`.
    #[qslot]
    fn provisional_stash_at(&self, row: i32) -> bool {
        usize::try_from(row).is_ok_and(|row| self.provisional_tip_drawn_as(row, "stash"))
    }

    /// Whether a right-click on the row opens nothing while the entry is on
    /// the graph (`provisional.rs`). Asked as the press lands, so read fresh.
    #[qslot]
    fn provisional_menu_shut_at(&self, row: i32) -> bool {
        usize::try_from(row).map_or(self.provisional_on, |row| self.provisional_menu_shut(row))
    }

    /// The rows the deletes out have taken off the screen
    /// (`RepoTab.goneRows`), handed on whole: the refs whose chips to leave
    /// undrawn, every delete's, and for a worktree going its chip (the
    /// folder's name) or the branch whose mark it is; a name no longer
    /// handed puts its chip back, as a refused delete does. The keys are
    /// built here — what a chip answers to is not the page's business.
    #[qslot]
    fn set_gone(&mut self, rows: crate::encode::One<crate::ops::Rows>) {
        let keys = crate::encode::gone_keys(
            &rows.branch,
            &rows.remote,
            &rows.tag,
            &rows.worktree_chip,
            &rows.worktree_branch,
        );
        if self.gone_chips == keys {
            return;
        }
        self.gone_chips = keys;
        self.stats_changed();
    }

    #[qslot]
    fn attach(&mut self, tab_id: i32) {
        self.tab_id = tab_id;
        let consumer = crate::hub::Wake::drain(self, Self::drain);
        self.feed = crate::hub::attach_feed(tab_id, |f| &f.graph, consumer);
    }

    /// The tab now stands in another worktree of the same repository,
    /// with a swapped session (`Hub::restand_tab`).
    ///
    /// The rows stay: linked worktrees share every commit and ref, and the
    /// new session's first pass arrives as one replacement that keeps the
    /// reader's place ([`FirstPass::Swapped`]). So does `generation`: the
    /// new session counts on from this graph's record
    /// (`platitude_core::session::DrawnGraph`).
    ///
    /// [`FirstPass::Swapped`]: platitude_core::session::FirstPass::Swapped
    #[qslot]
    fn restand(&mut self) {
        // A grow still out was the old session's to answer, and it never
        // will: the footer would wait for as long as the page stands.
        self.growing = false;
        // The discard log's entry was the old session's to walk: the new one
        // walks without it, and every row would read as passed over.
        self.drop_provisional();
        // So were the band's marks: the new session starts with neither
        // and says only a change (`log::tell_graph_stale` /
        // `tell_graph_silent`), and the old one's last word may be among
        // the reads the swap dropped.
        self.stale = false;
        self.silent = false;
        self.stats_changed();
    }

    /// The tail was pressed: load the next step of history. Refused for an
    /// uncut window and while a press is out — a second would cancel the
    /// first's walk and land the same commits.
    #[qslot]
    fn grow_window(&mut self) {
        if !self.truncated || self.growing {
            return;
        }
        self.growing = true;
        self.stats_changed();
        crate::hub::with_session(self.tab_id, |s| s.grow_log_window());
    }

    /// Automation: graph passes reaching `step` fail where they would
    /// have walked, and one is asked for in the same call. The fault goes
    /// in at the walk so the pass leaves by its ordinary reporting arm —
    /// how `STALE GRAPH` gets photographed (`graph-stopped` /
    /// `graph-stale`).
    ///
    /// The slot stands in every build and does nothing without the harness
    /// (rules-refs/app-ui.md「`#[qslot]` に `#[cfg]` は効かない」).
    #[qslot]
    fn fail_graph_pass(&mut self, step: String) {
        crate::harness::fail_graph_pass(self.tab_id, &step);
    }

    /// Automation: passes stop walking as if this window's first status
    /// had not arrived, and one is asked for in the same call. Answers
    /// whether the hold had been up, so a run cannot take a landing it
    /// never arranged for its own. Stands in every build, as
    /// [`Self::fail_graph_pass`] does.
    #[qslot]
    fn let_the_worktree_row_through(&mut self) -> bool {
        crate::harness::let_the_worktree_row_through(self.tab_id)
    }

    /// Automation: one more pass while the hold stays up; answers whether
    /// the hold was up. Ask it after a write: the hold keeps this window's
    /// row from appearing, which is what ordinarily brings the next pass (a
    /// stopped replay moves no branch), so a stopped operation's landing
    /// would get no pass to turn down. Stands in every build, as
    /// [`Self::fail_graph_pass`] does.
    #[qslot]
    fn walk_again_while_held(&mut self) -> bool {
        crate::harness::walk_again_while_held(self.tab_id)
    }

    /// Row index of a commit (sidebar jump); -1 when absent.
    #[qslot]
    fn row_of(&self, oid_hex: String) -> i32 {
        self.row_of_hex(&oid_hex).map_or(-1, |i| i as i32)
    }

    /// The ids of the commits between two places, ends included, in walk
    /// order — what a Shift click reaches; a row of uncommitted work between
    /// them is no commit to choose. One crossing: a range can be the whole
    /// window, and asking per row would put a walk of the history on a click
    /// (internal-docs/性能.md §設計規則).
    #[qslot]
    fn oids_between(&self, from: i32, to: i32) -> Vec<String> {
        let (lo, hi) = if from <= to { (from, to) } else { (to, from) };
        let lo = usize::try_from(lo).unwrap_or(0);
        let Ok(hi) = usize::try_from(hi) else {
            return Vec::new();
        };
        self.rows
            .get(lo..=hi.min(self.rows.len().saturating_sub(1)))
            .unwrap_or_default()
            .iter()
            .filter(|r| r.names_a_commit())
            .map(|r| r.oid_hex.clone())
            .collect()
    }

    /// The ones of `ids` this graph still has, in walk order — a choice
    /// (held by id) after a background pass rewrote the rows. Walk order
    /// because both readings of a choice depend on it: a comparison
    /// measures from the older end, and a merged file list takes a path's
    /// status from the newest commit that touched it
    /// (`details::union_files`).
    #[qslot]
    fn present_oids(&self, ids: Vec<String>) -> Vec<String> {
        let mut held: Vec<(usize, String)> = ids
            .into_iter()
            .filter_map(|hex| Some((self.row_of_hex(&hex)?, hex)))
            .collect();
        held.sort_unstable();
        held.into_iter().map(|(_, hex)| hex).collect()
    }

    /// The rows a choice of commits names (`item::ChosenRow`), off the
    /// rows with no git run. The order handed in is the order handed back
    /// — [`Self::present_oids`]'s walk order, whatever order the presses
    /// came in. One index lookup per id: filtering the loaded rows would
    /// put a walk of the history on a click. Each row carries the lanes to
    /// its neighbours in the list (`GraphModel::chosen_lanes`).
    #[qslot]
    fn chosen_rows(&self, ids: Vec<String>) -> ChosenRows {
        let drawn: Vec<usize> = ids
            .iter()
            .filter_map(|hex| self.row_of_hex(hex))
            .filter(|&row| row < self.rows.len())
            .collect();
        ChosenRows::new(
            drawn
                .iter()
                .zip(self.chosen_lanes(&drawn))
                .filter_map(|(&row, lanes)| Some(ChosenRow::of(self.rows.get(row)?, lanes)))
                .collect(),
        )
    }

    /// The row "the newest commit" names, or -1 where the window holds
    /// none (`item::newest_commit_row` has the rule), for readers with only
    /// row numbers to go by.
    #[qslot]
    fn newest_commit_row(&self) -> i32 {
        super::item::newest_commit_row(&self.rows).map_or(-1, |i| i as i32)
    }

    /// Whose uncommitted row `row` is, where it is not this window's own:
    /// the worktree's `name` (what the read-only gestures branch on), its
    /// `path` (what a double-click opens in a tab of its own), whether it is
    /// the repository's own (`home` — the house its name wears instead of
    /// the tree, デザイン規約 §ref の種別「名前の印」) and the six `tally`s it
    /// shows beside its words. By row index, not off the view — the view's
    /// tallies are this window's own. `undefined` for every other row. Which
    /// row a worktree's is now is `rowOfKey`'s to say.
    #[qslot]
    fn carried_at(&self, row: i32) -> Optional<CarriedRow> {
        Optional::new(
            usize::try_from(row)
                .ok()
                .and_then(|row| self.carried.get(&row))
                .cloned(),
        )
    }

    /// Whether the other worktree at `path` holds uncommitted work, as its
    /// last reading found it — its row drawn here or hidden by the rules
    /// (`RepoSession::carries_work`); false with no session. What the
    /// WORKTREE card's `worktree remove` greys on (`RefMenuFacts.cardChanged`):
    /// hiding a row is no reason for the press to come back.
    #[qslot]
    fn carries_work(&self, path: String) -> bool {
        crate::hub::from_session(self.tab_id, |s| s.carries_work(&path)).unwrap_or(false)
    }

    /// What row `row` is, as a page holds it across passes (`key.rs`):
    /// `undefined` past the rows.
    #[qslot]
    fn key_at(&self, row: i32) -> Optional<RowKey> {
        Optional::new(usize::try_from(row).ok().and_then(|row| self.key_of(row)))
    }

    /// Where the commit row `row` stood before the rows were rewritten
    /// stands now, -1 for a row that was no commit — a worktree's row moves
    /// with its worktree, not with the rows around it — or is drawn no
    /// more: what keeps the rows on screen through a reread
    /// (`GraphRowWalk.screenShift`). Asked as the drain's stats go out.
    #[qslot]
    fn row_now_of(&self, row: i32) -> i32 {
        usize::try_from(row)
            .ok()
            .and_then(|row| self.commit_row_now(row))
            .and_then(|row| i32::try_from(row).ok())
            .unwrap_or(-1)
    }

    /// Which row `key` names now, or -1 where this pass draws none of it — a
    /// commit gone or outside the window, a worktree gone clean, this
    /// window's tree with nothing to commit. One question for every kind of
    /// row (`RepoPage.readKey`, `GraphRowWalk.handKey`).
    #[qslot]
    fn row_of_key(&self, key: Optional<RowKey>) -> i32 {
        key.as_ref()
            .and_then(|key| self.row_by_key(key))
            .and_then(|row| i32::try_from(row).ok())
            .unwrap_or(-1)
    }

    /// The stash the commit's row is, by its commit (`GraphRowItem::stash_ref`);
    /// empty for a row that is no stash, and for a commit no row carries.
    #[qslot]
    fn stash_ref_of(&self, oid_hex: String) -> String {
        self.row_of_hex(&oid_hex)
            .and_then(|i| self.rows.get(i))
            .map(|r| r.stash_ref.clone())
            .unwrap_or_default()
    }

    /// Whether a remote already has this commit — what the "rewrites
    /// published history" warnings read. Off the row's walk mark
    /// (`session::published`), so a menu has it in its opening frame; a
    /// `git rev-list` would land after the card and move its edge under the
    /// hand (デザイン規約 §メニュー). A hidden branch's commit has no row and
    /// says so all the same (`GraphModel::asked_rows`), as every question
    /// below; false for one past the window.
    #[qslot]
    fn published_at(&self, oid_hex: String) -> bool {
        crate::encode::oid_arg(&oid_hex).is_some_and(|oid| self.published(&oid))
    }

    /// Which remotes already have this commit, off the walk's rows
    /// (`publish::holders`) — what a link to its page on a remote is
    /// offered on, so the menu has it in its opening frame. `tips` are the
    /// commits remote-tracking branches stand on, each with the remote it
    /// belongs to as an index into the asker's list; the answer is those
    /// indices, each once, in order. Empty for a commit no tip reaches.
    #[qslot]
    fn remotes_holding(&self, oid_hex: String, tips: Listed<RemoteTip>) -> Vec<i32> {
        let Some(oid) = crate::encode::oid_arg(&oid_hex) else {
            return Vec::new();
        };
        let tips: Vec<(Oid, u32)> = tips
            .iter()
            .filter_map(|tip| {
                Some((
                    crate::encode::oid_arg(&tip.oid)?,
                    u32::try_from(tip.owner).ok()?,
                ))
            })
            .collect();
        let held = platitude_core::publish::holders(self.asked_rows(), oid, &tips);
        (0..64).filter(|at| held & (1u64 << at) != 0).collect()
    }

    /// Whether rebasing HEAD onto this commit would rewrite one a remote
    /// already has — the `rewrites pushed commits` note the `rebase` row of
    /// both menus wears (`RefRowMenu`, `CommitMenuState`). `<ref>..HEAD` is
    /// a set no single mark answers, so it is walked off the rows' order and
    /// marks; git would answer after the card is up (デザイン規約
    /// §行が読む答えはどこから来るか). `head` is the HEAD of the reading the
    /// menu stands on (its `tree.headOid`), the HEAD the rest of the card is
    /// about.
    #[qslot]
    fn rebase_rewrites_published(&self, onto_oid_hex: String, head_oid_hex: String) -> bool {
        let (Some(onto), Some(head)) = (
            crate::encode::oid_arg(&onto_oid_hex),
            crate::encode::oid_arg(&head_oid_hex),
        ) else {
            return false;
        };
        platitude_core::publish::range_rewrites_published(self.asked_rows(), head, onto)
    }

    /// Whether `branch --delete` would go through for the branch whose
    /// tip is `tip_hex`, off the walk's rows: `yes` / `no`, or empty where
    /// the window cannot say — the menu then asks git
    /// (`RepoTab.checkBranchDelete`). Measured from git's reference
    /// (`publish::delete_reference`): `upstream_hex` where the listing
    /// resolves one, else `head_hex` (the one record's; empty before the
    /// first read).
    #[qslot]
    fn branch_delete_merged(
        &self,
        tip_hex: String,
        upstream_hex: String,
        head_hex: String,
    ) -> String {
        let Some(tip) = crate::encode::oid_arg(&tip_hex) else {
            return String::new();
        };
        let reference = platitude_core::publish::delete_reference(
            crate::encode::oid_arg(&upstream_hex),
            crate::encode::oid_arg(&head_hex),
        );
        let Some(reference) = reference else {
            return String::new();
        };
        match self.reaches_between(reference, tip) {
            Some(true) => "yes".to_string(),
            Some(false) => "no".to_string(),
            None => String::new(),
        }
    }

    /// How the branch HEAD is on has the commit `oid_hex` — whether HEAD's
    /// commit `head_hex` reaches it, and down a straight line or past a
    /// merge —, off the walk's rows: `menu::History`'s word, or empty where
    /// the window cannot say, which git answers at the press. What greys a
    /// graph row's rewrites, and any row's merge and rebase of a commit the
    /// branch has already (`GitFacts.menuOn`).
    #[qslot]
    fn history_of(&self, oid_hex: String, head_hex: String) -> String {
        let (Some(oid), Some(head)) = (
            crate::encode::oid_arg(&oid_hex),
            crate::encode::oid_arg(&head_hex),
        ) else {
            return String::new();
        };
        self.asked_history(oid, head)
            .map_or("", platitude_core::menu::History::word)
            .to_string()
    }

    /// How many parents the drawn commit `oid_hex` has — the walk's `%P`,
    /// whole even where a parent lies past the window —; -1 where it has
    /// no row (`GitFacts.menuOn`).
    #[qslot]
    fn parent_count(&self, oid_hex: String) -> i32 {
        crate::encode::oid_arg(&oid_hex)
            .and_then(|oid| self.row_at(&oid))
            .map_or(-1, |row| {
                i32::try_from(self.parents_of(row).len()).unwrap_or(i32::MAX)
            })
    }

    /// Where a shallow clone's history stops against the commit `oid_hex`
    /// (`menu::Shallow::word`): `edge`, `on-edge`, or empty where nothing
    /// the window knows of stops under it (`GitFacts.menuOn`).
    #[qslot]
    fn shallow_at(&self, oid_hex: String) -> String {
        crate::encode::oid_arg(&oid_hex)
            .map_or(platitude_core::menu::Shallow::Whole, |oid| {
                self.shallow_of(&oid)
            })
            .word()
            .to_string()
    }

    /// How many parents the first parent of the drawn commit `oid_hex` has
    /// — what a squash of it folds into (`GitFacts.menuOn`); -1 where
    /// either has no row.
    #[qslot]
    fn first_parent_parents(&self, oid_hex: String) -> i32 {
        crate::encode::oid_arg(&oid_hex)
            .and_then(|oid| self.first_parent_row(&oid))
            .map_or(-1, |row| {
                i32::try_from(self.parents_of(row).len()).unwrap_or(i32::MAX)
            })
    }

    /// Whether a merge or a rebase onto `oid_hex` only moves the branch on
    /// HEAD's commit `head_hex` forward — the commit has HEAD's in its
    /// history —, off the drawn rows: `yes` / `no`, or empty where the
    /// window cannot say (`GitFacts.menuOn`).
    #[qslot]
    fn fast_forwards(&self, oid_hex: String, head_hex: String) -> String {
        let (Some(oid), Some(head)) = (
            crate::encode::oid_arg(&oid_hex),
            crate::encode::oid_arg(&head_hex),
        ) else {
            return String::new();
        };
        match self.reaches_between(oid, head) {
            Some(true) => "yes".to_string(),
            Some(false) => "no".to_string(),
            None => String::new(),
        }
    }

    /// The colour each side of a conflict is drawn in, both at once
    /// (`encode::conflict_side_colors` decides).
    #[qslot]
    fn side_colors(&self, ours: String, theirs: String) -> One<SideColors> {
        let (ours, theirs) = self.conflict_colors(&ours, &theirs);
        One::new(SideColors { ours, theirs })
    }

    /// Re-reads the assigned pictures onto the rows already loaded, in
    /// place as `remark_notified` does — not by re-walking: git knows
    /// nothing of an assignment.
    #[qslot]
    fn refresh_avatars(&mut self) {
        let avatars = crate::hub::AvatarUrls::current();
        let mut ranges = Vec::new();
        for i in 0..self.rows.len() {
            let url = avatars.url_of(&self.rows[i].author_email);
            if self.rows[i].avatar_url != url {
                self.rows[i].avatar_url = url;
                crate::models::notify::push_run(&mut ranges, i);
            }
        }
        self.notify_runs(ranges);
    }

    /// How many loaded rows carry a picture. Automation only: QML cannot
    /// walk this model's rows, so a count there reads zero.
    #[qslot]
    fn avatar_row_count(&self) -> i32 {
        self.rows
            .iter()
            .filter(|row| !row.avatar_url.is_empty())
            .count() as i32
    }

    /// The authors of the loaded rows as the settings card lists them, one
    /// per person (`item::author_choices`). Read when the card opens, off
    /// the rows — no git runs.
    #[qslot]
    fn author_choices(&self, prefill_name: String, prefill_email: String) -> Vec<String> {
        super::item::author_choices(&self.rows, &prefill_name, &prefill_email)
    }

    /// Puts the find bar's line to the rows, lighting the ones it is in.
    /// An empty or whitespace line is no search: the marks come off and
    /// `matchCount` goes to zero.
    #[qslot]
    fn set_find(&mut self, text: String) {
        let next = Query::new(&text);
        if next == self.query {
            return;
        }
        self.query = next;
        self.searching = self.query.is_some();
        self.short_of_an_oid = self.query.as_ref().is_some_and(Query::short_of_an_oid);
        self.remark_notified();
        self.stats_changed();
    }

    /// Row of the first match at or after `from`, wrapping to the first
    /// match of all when there is none below; -1 when nothing matches.
    /// Where an incremental search lands.
    #[qslot]
    fn match_from(&self, from: i32) -> i32 {
        self.match_rows()
            .find(|row| *row >= from)
            .or_else(|| self.match_rows().next())
            .unwrap_or(-1)
    }

    /// Row of the next match after `row`, wrapping past the end.
    #[qslot]
    fn match_after(&self, row: i32) -> i32 {
        self.match_rows()
            .find(|r| *r > row)
            .or_else(|| self.match_rows().next())
            .unwrap_or(-1)
    }

    /// Row of the previous match before `row`, wrapping past the start.
    #[qslot]
    fn match_before(&self, row: i32) -> i32 {
        self.match_rows()
            .rfind(|r| *r < row)
            .or_else(|| self.match_rows().next_back())
            .unwrap_or(-1)
    }

    /// Which match this row is, counting from 1; 0 when it is not one.
    /// The left half of the bar's count.
    #[qslot]
    fn match_ordinal(&self, row: i32) -> i32 {
        self.match_rows()
            .position(|r| r == row)
            .map_or(0, |i| i as i32 + 1)
    }

    /// Full commit id at a row.
    #[qslot]
    fn oid_at(&self, row: i32) -> String {
        usize::try_from(row)
            .ok()
            .and_then(|i| self.rows.get(i))
            .map(|r| r.oid_hex.clone())
            .unwrap_or_default()
    }

    /// The lane a row's node stands on, -1 past the rows — asked of a row
    /// the view may not have built yet, whose node an arrow or a jump brings
    /// into the lane column (`GraphRowWalk.revealNode`, `GraphFind.goToMatch`).
    #[qslot]
    fn lane_at(&self, row: i32) -> i32 {
        usize::try_from(row)
            .ok()
            .and_then(|i| self.rows.get(i))
            .map_or(-1, |r| r.node_lane)
    }

    /// The chips of a row, as its delegate hands them to the chip column —
    /// read when a menu opens on the row (`CommitRowMenu`).
    #[qslot]
    fn labels_at(&self, row: i32) -> Chips {
        usize::try_from(row)
            .ok()
            .and_then(|i| self.rows.get(i))
            .map(|r| r.labels.clone())
            .unwrap_or_default()
    }

    /// The lanes of a row, spelled, for the smoke hooks: whether a lane is
    /// dotted is not a question a screenshot answers.
    #[qslot]
    fn geometry_at(&self, row: i32) -> String {
        usize::try_from(row)
            .ok()
            .and_then(|i| self.rows.get(i))
            .map(|r| crate::encode::spell_lanes(&r.geometry))
            .unwrap_or_default()
    }
}
impl GraphModel {
    fn conflict_colors(&self, ours: &str, theirs: &str) -> (i32, i32) {
        crate::encode::conflict_side_colors(
            (self.colour_of_ref(ours), ours),
            (self.colour_of_ref(theirs), theirs),
        )
    }

    /// The lane colour of the row a ref sits on, as a graph palette index;
    /// nothing when no loaded row carries that name. A conflicted file's
    /// diff paints each side in its branch's graph colour.
    fn colour_of_ref(&self, name: &str) -> Option<i32> {
        if name.is_empty() {
            return None;
        }
        self.rows
            .iter()
            .find(|r| r.labels.iter().any(|chip| chip.name == name))
            .map(|r| r.node_color)
    }
}
