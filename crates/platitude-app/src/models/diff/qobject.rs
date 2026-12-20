//! Everything QML sees of the diff pane: the properties it binds to and
//! the file reads it asks for. What its feed hands it is `drain`'s.
//!
//! One `#[qobject]` block, and it cannot be split further — QMetaInfo is
//! built per file (structure.md §分割).

use super::*;

#[qobject(Base = QListModel, ConvertToCamelCase, NoQmlElement)]
impl DiffModel {
    qproperty!("widestNo", Member = widest_no, Notify = changed);
    // Through a getter: a value QML wrote would not reach Rust (encode::tests::wire_qml).
    qproperty!("widestLines", Read = widest_lines, Notify = changed);
    fn widest_lines(&self) -> &Candidates {
        &self.widest_lines
    }
    qproperty!("rowsGen", Member = rows_gen, Notify = changed);
    qproperty!("commitBands", Member = commit_bands, Notify = changed);
    qproperty!("split", Member = split, Notify = changed);
    qproperty!("title", Member = title, Notify = changed);
    qproperty!("tallyPlus", Member = tally_plus, Notify = changed);
    qproperty!("tallyMinus", Member = tally_minus, Notify = changed);
    qproperty!("tallyPlusCut", Member = tally_plus_cut, Notify = changed);
    qproperty!("tallyMinusCut", Member = tally_minus_cut, Notify = changed);
    qproperty!("isBinary", Member = is_binary, Notify = changed);
    qproperty!("isNewFile", Member = is_new_file, Notify = changed);
    qproperty!("wholeWhy", Member = whole_why, Notify = changed);
    qproperty!("modeFrom", Member = mode_from, Notify = changed);
    qproperty!("modeTo", Member = mode_to, Notify = changed);
    qproperty!("isCombined", Member = is_combined, Notify = changed);
    qproperty!("unmerged", Member = unmerged, Notify = changed);
    qproperty!("embedded", Member = embedded, Notify = changed);
    qproperty!("embeddedSha8", Member = embedded_sha8, Notify = changed);
    qproperty!("loading", Member = loading, Notify = changed);
    qproperty!("relabelled", Member = relabelled, Notify = changed);
    // Whether the rows are the parts' exact layout, or the read with none
    // over it: a press on them is placed where it stands
    // (`stage::PressedOn`). A part laid as read (`parts::After::exact`)
    // holds the marks until the read after its answer.
    qproperty!("laidExact", Read = laid_exact, Notify = changed);
    pub(super) fn laid_exact(&self) -> bool {
        self.laid.as_ref().is_none_or(|laid| laid.exact)
    }
    qproperty!("unread", Member = unread, Notify = changed);
    qproperty!("unreadCommand", Member = unread_command, Notify = changed);
    qproperty!("carriedAt", Member = current_at, Notify = changed);
    qproperty!("coloured", Member = coloured, Notify = changed);
    // Whether the gaps' openers and the opened lines' colours have all come
    // (`opened`): nothing is drawn from it — a headless run waits on it
    // (`DiffPane.diffSettled`), as on `coloured`.
    qproperty!("gapsSettled", Read = gaps_settled_now, Notify = changed);
    fn gaps_settled_now(&self) -> bool {
        self.gaps_settled()
    }
    qproperty!("previewKind", Member = preview_kind, Notify = changed);
    qproperty!("previewOldUrl", Member = preview_old_url, Notify = changed);
    qproperty!("previewNewUrl", Member = preview_new_url, Notify = changed);
    qproperty!("previewVector", Member = preview_vector, Notify = changed);
    qproperty!(
        "previewOldSize",
        Member = preview_old_size,
        Notify = changed
    );
    qproperty!(
        "previewNewSize",
        Member = preview_new_size,
        Notify = changed
    );
    qproperty!("fingerprint", Member = fingerprint, Notify = changed);
    qproperty!("endingKind", Member = ending_kind, Notify = changed);
    qproperty!("endingFrom", Member = ending_from, Notify = changed);
    qproperty!("endingTo", Member = ending_to, Notify = changed);
    qproperty!("endingLines", Member = ending_lines, Notify = changed);
    qproperty!("endingScope", Member = ending_scope, Notify = changed);
    qproperty!("endingExt", Member = ending_ext, Notify = changed);
    qproperty!("selActive", Read = sel_active, Notify = changed);
    fn sel_active(&self) -> bool {
        self.selection.is_some()
    }
    qproperty!("selHasNew", Member = sel_has_new, Notify = changed);
    qproperty!("selRemoved", Member = sel_removed, Notify = changed);
    // The find bar's answers (`DiffFindBar`): properties, so the count
    // follows a re-lay nobody typed for.
    qproperty!("findCount", Member = find_count, Notify = changed);
    qproperty!("findAt", Member = find_at, Notify = changed);
    qproperty!("findSearching", Member = find_searching, Notify = changed);
    qproperty!("findError", Member = find_error, Notify = changed);

    #[qsignal]
    pub(super) fn changed(&mut self);

    /// The rows on screen are about to be swapped for one column's or two
    /// (`relay_rows`) — emitted before any moves, so `DiffScrollPlace`
    /// takes the place off a view still standing.
    ///
    /// Handlers must not call back into this model: `relay_rows` holds the
    /// borrow while it goes out.
    #[qsignal]
    pub(super) fn rows_replacing(&mut self);

    /// A re-read of the file on screen is about to move its rows
    /// (`lay_out_kept`, a write of this window's or an edit from outside):
    /// what moves on screen from here to `rows_arrived` is the read's, no
    /// reader's doing (デザイン規約 §hover のツールチップ「外乱では閉じない」).
    /// Handlers must not call back into this model, as above.
    #[qsignal]
    pub(super) fn rows_arriving(&mut self);

    /// …and the rows it brought are in, the properties told: the pane weighs
    /// where the row under the hand went (`RowKeep.arrived`).
    #[qsignal]
    pub(super) fn rows_arrived(&mut self);

    #[qslot]
    fn attach(&mut self, tab_id: i32) {
        self.tab_id = tab_id;
        let consumer = crate::hub::Wake::drain(self, Self::drain);
        self.feed = crate::hub::attach_feed(tab_id, |f| &f.diff, consumer);
    }

    /// One column or two (`relay_rows`) — the band's toggle, and the saved
    /// choice as the page opens.
    #[qslot]
    fn set_split(&mut self, split: bool) {
        if self.split == split {
            return;
        }
        self.relay_rows(split);
        self.changed();
    }

    /// The find bar's lines as typed, read as the options say, searched at
    /// once over the rows that stand; empty text takes the marks off. The
    /// bar then asks where to stand (`find_from`).
    #[qslot]
    fn set_find(&mut self, text: String, match_case: bool, whole_word: bool, regex: bool) {
        self.set_find_query(
            text,
            platitude_core::textfind::Options {
                match_case,
                whole_word,
                regex,
            },
        );
        self.changed();
    }

    /// Stands on the first hit at or after `row`, round to the first; says
    /// its row, -1 for none.
    #[qslot]
    fn find_from(&mut self, row: i32) -> i32 {
        let at = self.find_from_row(row);
        self.changed();
        at
    }

    /// The next hit, round to the first past the last; its row, -1 for none.
    #[qslot]
    fn find_next(&mut self) -> i32 {
        let at = self.find_step(1);
        self.changed();
        at
    }

    /// The previous hit, round to the last before the first; its row, -1 for none.
    #[qslot]
    fn find_previous(&mut self) -> i32 {
        let at = self.find_step(-1);
        self.changed();
        at
    }

    /// How the split rows came out, for `diff-split` (a picture cannot say
    /// whether a removed line and its replacement were paired): `pairs=`
    /// del / add rows, `alone=` changed lines with an empty seat across,
    /// `both=` context rows.
    #[qslot]
    fn split_tally(&self) -> String {
        let mut pairs = 0;
        let mut alone = 0;
        let mut both = 0;
        for line in &self.lines {
            match (line.kind.as_str(), line.pair_kind.as_str()) {
                ("ctx", "ctx") => both += 1,
                ("del", "add") => pairs += 1,
                ("del", "") | ("", "add") => alone += 1,
                _ => {}
            }
        }
        format!(
            "split={} pairs={pairs} alone={alone} both={both}",
            self.split
        )
    }

    /// Diff of one file of a commit (vs its first parent).
    #[qslot]
    fn request_commit_file(
        &mut self,
        oid_hex: String,
        parent_hex: String,
        path: String,
        orig_path: String,
    ) {
        let Some(oid) = crate::encode::acted_oid("a commit to read a file of", &oid_hex) else {
            return;
        };
        let parent = crate::encode::oid_arg(&parent_hex);
        let target = DiffTarget::Commit {
            oid,
            parent,
            path: path.clone(),
            orig_path: crate::encode::optional_text(orig_path),
        };
        self.begin_request(path, target);
    }

    /// Diff of one file between two commits (a choice of exactly two —
    /// デザイン規約 §複数のコミットを選ぶ). `from_hex` is the older side.
    #[qslot]
    fn request_range_file(
        &mut self,
        from_hex: String,
        to_hex: String,
        path: String,
        orig_path: String,
    ) {
        let (Some(from), Some(to)) = (
            crate::encode::acted_oid("the older of two commits compared", &from_hex),
            crate::encode::acted_oid("the newer of two commits compared", &to_hex),
        ) else {
            return;
        };
        let target = DiffTarget::Range {
            from,
            to,
            path: path.clone(),
            orig_path: crate::encode::optional_text(orig_path),
        };
        self.begin_request(path, target);
    }

    /// One file as each of several chosen commits changed it, stacked
    /// (デザイン規約 §複数のコミットを選ぶ). `ids` are newest first (graph
    /// order).
    #[qslot]
    fn request_choice_file(&mut self, ids: Vec<String>, path: String, orig_path: String) {
        let mut oids = Vec::new();
        for hex in ids.iter().filter(|h| !h.is_empty()) {
            let Some(oid) = crate::encode::acted_oid("a chosen commit", hex) else {
                return;
            };
            oids.push(oid);
        }
        if oids.is_empty() {
            return;
        }
        let target = DiffTarget::Choice {
            oids,
            path: path.clone(),
            orig_path: crate::encode::optional_text(orig_path),
        };
        self.begin_request(path, target);
    }

    /// Diff of a worktree entry (bucket: staged/unstaged/untracked/
    /// conflicts).
    #[qslot]
    fn request_worktree(&mut self, bucket: String, path: String, orig_path: String) {
        let target = bucket_target(&bucket, &path, orig_path);
        self.begin_request(path, target);
    }

    /// The same read aimed at another worktree — `at` is its path
    /// (the read-only pane; `RepoSession::load_carried_diff`).
    #[qslot]
    fn request_carried(&mut self, at: String, bucket: String, path: String, orig_path: String) {
        let target = bucket_target(&bucket, &path, orig_path);
        self.begin_request_in(at, path, target);
    }

    /// `refresh_worktree` for a carried diff, on the other worktrees'
    /// slower tick. Aimed where the rows came from — the ordinary re-read
    /// would put this window's file of that name in a pane showing another
    /// worktree's.
    #[qslot]
    fn refresh_carried(
        &mut self,
        at: String,
        bucket: String,
        path: String,
        orig_path: String,
    ) -> bool {
        if self.loading || at != self.current_at {
            return false;
        }
        let target = bucket_target(&bucket, &path, orig_path);
        if diff_key(&target) != self.current_key {
            return false;
        }
        crate::hub::from_session(self.tab_id, |s| s.refresh_carried_diff(at, target)).is_some()
    }

    /// The page's tick: asks core whether the open worktree file
    /// changed (`RepoSession::refresh_diff`, silent when not). Sets no
    /// `loading` — most ticks find nothing. Ignored for another file or
    /// while a read is out.
    ///
    /// Returns whether a read went out — what `diff-tick` reads, since the
    /// read's usual answer is silence.
    #[qslot]
    fn refresh_worktree(&mut self, bucket: String, path: String, orig_path: String) -> bool {
        // A carried diff is re-read by `refresh_carried`.
        if self.loading || !self.current_at.is_empty() {
            return false;
        }
        let target = bucket_target(&bucket, &path, orig_path);
        if diff_key(&target) != self.current_key {
            return false;
        }
        crate::hub::from_session(self.tab_id, |s| s.refresh_diff(target)).is_some()
    }

    /// Draws the rows again with the parts pressed on them as they stand —
    /// a press took a hunk out, a refusal put it back (`RepoPage.restage`).
    #[qslot]
    fn restage(&mut self) {
        if self.restage_rows() {
            self.changed();
            self.rows_arrived();
        }
    }

    /// Moves the pane to `bucket`'s side of the file on screen with the rows
    /// it holds, asking nothing (`RepoPage.landAhead`): a press moved a file
    /// changed on one side only to the other, whose diff is the one read here
    /// line for line — the read as git printed it, without the parts drawn
    /// over it, which all went to that side. Its marks wait for that side's
    /// own read (`relabelled`). Where the rows are not the last read asked of
    /// the file (`holds_latest_read`: another file's, or one out still) it
    /// waits as [`Self::wait_for`] does.
    #[qslot]
    fn relabel_to(&mut self, bucket: String, path: String, orig_path: String) {
        if !self.holds_latest_read() {
            self.wait_for(bucket, path, orig_path);
            return;
        }
        let before = self.keys_on_screen();
        self.current_key = diff_key(&bucket_target(&bucket, &path, orig_path));
        self.title = path;
        // Nothing of the other side's is drawn over these rows.
        self.shown_print = None;
        self.shown_parts = Vec::new();
        self.laid = None;
        crate::hub::diff_drawn(self.tab_id, None, None, 0);
        self.fingerprint = String::new();
        // A read out for the other side is nobody's now (`wanted`).
        self.loading = false;
        self.relabelled = true;
        self.rows_arriving();
        let colors = std::mem::take(&mut self.shown_colors);
        self.lay_out(&colors, before.as_deref());
        self.shown_colors = colors;
        self.changed();
        self.rows_arrived();
    }

    /// Stands the pane on `bucket`'s side of `path` with nothing drawn,
    /// waiting, and asks nothing (`RepoPage.landAhead`): what that side holds
    /// after the press is git's to say, and a read asked before git answers
    /// shows it as it was — one out already is not drawn either
    /// (`drawn_from`).
    #[qslot]
    fn wait_for(&mut self, bucket: String, path: String, orig_path: String) {
        self.blank();
        self.current_key = diff_key(&bucket_target(&bucket, &path, orig_path));
        self.title = path;
        self.drawn_from = self.asks + 1;
        self.waiting();
        self.changed();
    }

    /// Opens the lines hidden over hunk `hunk` — after the last hunk for a
    /// negative one — `way` (`down` / `up`, as the row's `opens` names
    /// them), laying them in where they stand (`opened`). Answers
    /// whether any came in.
    #[qslot]
    fn open_gap(&mut self, hunk: i32, way: String) -> bool {
        let opened = self.open_gap_at(hunk, &way);
        if opened {
            self.changed();
        }
        opened
    }

    /// How many lines the gap over hunk `hunk` (after the last hunk for a
    /// negative one) still hides, none where no gap stands there — what
    /// `gap-up` / `gap-down` say is left after their press.
    #[qslot]
    fn gap_hidden(&self, hunk: i32) -> Optional<i32> {
        Optional::new(self.hidden_over(hunk))
    }

    /// Whether a press of `hunk` (or of its `line`, read as
    /// `encode::PartAt` reads them) takes every change the rows on screen
    /// show, in a diff a part can empty — the file row then leaves its side
    /// (`ops::Spot::whole`).
    #[qslot]
    fn takes_all(&self, hunk: i32, line: i32) -> bool {
        crate::encode::PartAt::of(hunk, line).is_some_and(|at| {
            self.laid_patches()
                .is_some_and(|patches| takes_all(patches, at))
        })
    }

    /// How many lines are marked `side` (`ours` / `theirs`), for
    /// `conflict-sides` — a picture cannot say every band is there.
    #[qslot]
    pub(super) fn side_count(&self, side: String) -> i32 {
        // Each side of a row names its side at most once, so this counts
        // lines (`encode::Marks`).
        let count = self
            .lines
            .iter()
            .flat_map(|line| std::iter::once(&line.marks.own).chain(line.marks.pair.as_ref()))
            .filter(|marks| marks.side == side)
            .count();
        i32::try_from(count).unwrap_or(i32::MAX)
    }

    // ---- the reader's own selection of the text (`selection`) --------

    // A negative row, byte or place names nothing (`text_position`): it
    // answers 0 or false, and moves nothing.

    /// Which byte of row `row`'s source line the place `at` (in
    /// `LineRuler`'s units) stands on.
    #[qslot]
    fn source_byte_at(&self, side: i32, row: i32, at: i32) -> i32 {
        LayoutPosition::new(row, at).map_or(0, |position| self.byte_at(side, position))
    }

    /// A press landed: the selection starts here, empty.
    ///
    /// Three arguments, the column first (`DiffSelection`), here and in the
    /// other selection slots: a QML caller left at another arity dies on a
    /// TypeError part-way through its handler, and a verb then goes
    /// silently to the watchdog — change every caller with the signature.
    #[qslot]
    fn begin_select(&mut self, side: i32, row: i32, at: i32) {
        let Some(position) = SourcePosition::new(row, at) else {
            return;
        };
        if self.start_select(side, position) {
            self.changed();
        }
    }

    /// The pointer moved during a drag (`drag_select`).
    #[qslot]
    fn extend_select(&mut self, side: i32, row: i32, at: i32) {
        let Some(position) = SourcePosition::new(row, at) else {
            return;
        };
        if self.drag_select(side, position) {
            self.changed();
        }
    }

    /// A double-click: the word under the pointer becomes the selection
    /// (`take_word`). `at` is the place of the character the pointer is
    /// over (`LineRuler.unitAt`), not a byte — which character a place
    /// spells is this side's to say.
    #[qslot]
    fn select_word(&mut self, side: i32, row: i32, at: i32) {
        let Some(position) = LayoutPosition::new(row, at) else {
            return;
        };
        if self.take_word(side, position) {
            self.changed();
        }
    }

    /// One whole row becomes the selection — a right-click outside
    /// whatever was selected (デザイン規約 §diff の中身をコピーする).
    #[qslot]
    fn select_row(&mut self, side: i32, row: i32) {
        let Ok(row) = usize::try_from(row) else {
            return;
        };
        if self.select_whole_row(side, row) {
            self.changed();
        }
    }

    /// Whether a place in the text is inside the selection — what a
    /// right-click asks before taking its own row instead. A place in the
    /// other column is outside it.
    #[qslot]
    fn selection_holds(&self, side: i32, row: i32, at: i32) -> bool {
        SourcePosition::new(row, at).is_some_and(|position| self.holds(side, position))
    }

    /// Where the selection's moving end stands (`moving_end`), or nothing
    /// where none stands.
    #[qslot]
    fn selection_end(&self) -> Ended {
        self.moving_end()
    }

    #[qslot]
    fn clear_select(&mut self) {
        if self.drop_selection() {
            self.changed();
        }
    }

    /// What the plain `Copy` puts on the clipboard: the lines of the
    /// selection's column it takes (`takes`), cut at the two ends, in the
    /// file's own bytes.
    #[qslot]
    fn selection_text(&self) -> String {
        self.copied_new()
    }

    /// What `Copy removed lines` puts there (`copied_removed`).
    #[qslot]
    fn removed_text(&self) -> String {
        self.copied_removed()
    }

    /// The file and the first and last line numbers a reference or a link to
    /// the selected lines points at (`line_span`), `undefined` for none.
    #[qslot]
    fn selection_lines(&self) -> Optional<LineSpan> {
        Optional::new(self.line_span())
    }

    #[qslot]
    fn clear(&mut self) {
        self.blank();
        self.changed();
    }
}
qml_register!(DiffModel, "DiffModel", singleton = false);
