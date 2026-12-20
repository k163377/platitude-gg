use super::*;
use menu::{RowLead, RowReach};
use platitude_core::remote::RemoteBranch;

#[qobject(Base = QAbstractItemModel, ConvertToCamelCase, NoQmlElement)]
impl NavSectionModel {
    qproperty!("total", Member = total, Notify = changed);
    qproperty!("holds", Member = holds, Notify = changed);
    qproperty!("shownRows", Member = shown_total, Notify = changed);
    qproperty!("runFiles", Member = run_files, Notify = changed);
    qproperty!("headName", Member = head_name, Notify = changed);
    qproperty!("headOid", Member = head_oid, Notify = changed);
    qproperty!("headHasRemote", Member = head_has_remote, Notify = changed);
    qproperty!("headHasPr", Member = head_has_pr, Notify = changed);
    qproperty!("headCounts", Read = head_counts_record, Notify = changed);
    qproperty!(
        "headUpstreamGone",
        Member = head_upstream_gone,
        Notify = changed
    );
    qproperty!("headRow", Member = head_row, Notify = changed);
    qproperty!("headShownName", Member = head_shown, Notify = changed);
    qproperty!("headUnderRow", Member = head_under_row, Notify = changed);
    qproperty!("headDepth", Member = head_depth, Notify = changed);
    qproperty!("graphEye", Read = section_graph_eye, Notify = changed);
    qproperty!("refsLoaded", Member = refs_loaded, Notify = changed);
    qproperty!("refsRevision", Member = refs_revision, Notify = refs_moved);
    qproperty!("carriedAt", Member = carried_at, Notify = changed);
    qproperty!("carriedName", Member = carried_name, Notify = changed);
    qproperty!("homeBranch", Member = home_branch, Notify = changed);
    qproperty!("treeView", Member = tree_view, Notify = changed);
    qproperty!(
        "pointedEolPath",
        Member = pointed_eol_path,
        Notify = changed
    );
    qproperty!(
        "pointedEolKind",
        Member = pointed_eol_kind,
        Notify = changed
    );
    qproperty!(
        "pointedEolFrom",
        Member = pointed_eol_from,
        Notify = changed
    );
    qproperty!("pointedEolTo", Member = pointed_eol_to, Notify = changed);
    qproperty!(
        "pointedEolLines",
        Member = pointed_eol_lines,
        Notify = changed
    );
    qproperty!(
        "pointedEolScope",
        Member = pointed_eol_scope,
        Notify = changed
    );
    qproperty!("pointedEolExt", Member = pointed_eol_ext, Notify = changed);

    // `head_counts` as one record (`encode::counts`), built as it is read.
    fn head_counts_record(&self) -> One<platitude_core::AheadBehind> {
        One::new(self.head_counts)
    }

    // What the eye of the section says, hidden whole or not.
    fn section_graph_eye(&self) -> String {
        self.graph_eye("", true).to_string()
    }

    /// Names the row the pointer is on, so its line-ending sentence can be
    /// built; an empty path clears it. Automation writes it too, since
    /// hover cannot be injected headless.
    #[qslot]
    pub(super) fn point_eol(&mut self, path: String) {
        let notice = self
            .eol_marks_here()
            .find(|m| m.path == path)
            .map(|m| &m.notice);
        let words = crate::encode::ending_words(notice);
        if path == self.pointed_eol_path
            && words.kind == self.pointed_eol_kind
            && words.from == self.pointed_eol_from
            && words.to == self.pointed_eol_to
            && words.lines == self.pointed_eol_lines
            && words.scope == self.pointed_eol_scope
            && words.ext == self.pointed_eol_ext
        {
            return;
        }
        self.pointed_eol_path = path;
        self.pointed_eol_kind = words.kind;
        self.pointed_eol_from = words.from;
        self.pointed_eol_to = words.to;
        self.pointed_eol_lines = words.lines;
        self.pointed_eol_scope = words.scope;
        self.pointed_eol_ext = words.ext;
        self.changed();
    }

    /// Whether this bucket still marks `path`'s line endings — what a
    /// card out, or asked for, on that row is weighed against once the
    /// status has been read again (`WipPane.weighEol`).
    #[qslot]
    pub(super) fn eol_marked(&self, path: String) -> bool {
        self.eol_marks_here().any(|m| m.path == path)
    }

    // Said only when the rows changed (`drain`'s `arrived`), not on every
    // status: a partial stage moves no row. A wait on "the status was
    // read" listens to `WorktreeModel.changed` instead.
    #[qsignal]
    pub(super) fn changed(&mut self);

    /// A read is about to move this list's rows (`drain`) — or the stage
    /// presses are, drawing the status again ahead of git in place of the
    /// status a press brings (`restage`): what moves on screen from here to
    /// `rows_arrived` moves as an arrival does, not as the reader's doing
    /// (デザイン規約 §hover のツールチップ「外乱では閉じない」). Not said
    /// for what the reader moves in the list itself — a filter, a fold, the
    /// tree toggle.
    #[qsignal]
    pub(super) fn rows_arriving(&mut self);

    /// …and the rows it brought are in, the properties told: the pane
    /// weighs where the row under the hand went (`RowKeep.arrived`).
    #[qsignal]
    pub(super) fn rows_arrived(&mut self);

    // A refs snapshot arrived, whether or not it moved anything. Not
    // `changed`, which stays quiet on identical rows: what waits on a
    // write's listing is still owed when the rows come back the same
    // (`RepoPage`'s `onRefsSettled`: a move's landing, a delete's row).
    #[qsignal]
    pub(super) fn refs_settled(&mut self);

    /// A new refs snapshot arrived (a republished `Arc` stays quiet). What
    /// expensive re-derivations wait on: `refs_settled` fires every status
    /// tick, and a git spawn off it would poll at the tick rate.
    #[qsignal]
    pub(super) fn refs_moved(&mut self);

    /// A stash listing arrived, whether or not it moved anything.
    ///
    /// Separate from `refs_settled`: a write reads the stashes beside the
    /// refs, each listing on a feed of its own (`session::write`), so reading
    /// the refs' arrival as theirs puts a dropped stash back on screen until
    /// its listing lands (デザイン規約 §消す操作は先に画面から消す).
    #[qsignal]
    pub(super) fn stashes_settled(&mut self);

    /// A worktree listing arrived, whether or not it moved anything — a
    /// listing of its own, as the stashes' is: the worktree a removal took
    /// away waits on it. Left unwired, that row stands in until the next
    /// poll tick, and only runs whose refs read comes later look quick
    /// (green on Windows, slow on Linux).
    #[qsignal]
    pub(super) fn worktrees_settled(&mut self);

    /// Wires this instance to one section's data feed. `section`:
    /// `branches` / `remotes` / `worktrees` / `stashes` / `tags`. The
    /// worktree's changed files come through [`Self::attach_worktree`].
    #[qslot]
    fn attach_section(&mut self, tab_id: i32, section: String) {
        self.attach_section_feed(tab_id, section);
    }

    /// Wires this instance to one bucket run of the worktree's changed
    /// files — `conflicts` / `unstaged` / `staged`, each a list with its
    /// own share and scroll of the WIP pane.
    ///
    /// Only what is **shown** is one run's: every instance holds the whole
    /// status, so a page can ask any of them about any file.
    #[qslot]
    fn attach_worktree(&mut self, tab_id: i32, run: String) {
        self.attach_worktree_feed(tab_id, run);
    }

    /// Wires this instance to **another** worktree's changed files, as
    /// one list (why: `attach_carried_feed`).
    #[qslot]
    fn attach_carried(&mut self, tab_id: i32) {
        self.attach_carried_feed(tab_id);
    }

    /// The tab now stands in another worktree (`Hub::restand_tab`): a
    /// file list goes back to waiting, not to empty — no rows would read
    /// as a clean tree of a worktree not yet read (`Source::Waiting`).
    ///
    /// Not for the sections a repository owns (branches, remotes, tags,
    /// stashes, worktrees): linked worktrees share them, so they stay drawn.
    #[qslot]
    fn restand(&mut self) {
        self.take(Source::Waiting);
        self.staged_from = None;
        self.eol_marks = Arc::default();
        self.carried_at = String::new();
        self.carried_name = String::new();
        self.reshape();
        self.changed();
    }

    /// The stage presses out over this tree moved (`RepoTab.stagingSeq`): a
    /// press moved rows at once, or git's answer put them back. Draws the
    /// status this list holds again, on the same turn — a status read's own
    /// moves, said the same way (`rows_arriving` … `rows_arrived`), as that is
    /// what they stand in for (デザイン規約 §バケツごとの一覧と、ペインの分け方).
    #[qslot]
    fn restage(&mut self) {
        if self.restage_files() {
            self.show_arrival();
        }
    }

    /// Shows rows as already gone: the names the page has asked git to
    /// delete, every delete out's; a name no longer handed comes back
    /// (デザイン規約 §消す操作は先に画面から消す). When it goes back is the
    /// page's call (`hidden`); a name no row here carries changes nothing.
    #[qslot]
    fn set_hidden(&mut self, names: Vec<String>) {
        let hidden: Vec<String> = names.into_iter().filter(|name| !name.is_empty()).collect();
        if self.hidden == hidden {
            return;
        }
        self.hidden = hidden;
        self.reshape();
        self.changed();
    }

    /// Draws `branches` as held by no other worktree: the ones holding them
    /// are being removed (デザイン規約 §消す操作は先に画面から消す). A branch no
    /// longer handed gets its mark back.
    #[qslot]
    fn set_released(&mut self, branches: Vec<String>) {
        if self.released == branches {
            return;
        }
        self.released = branches;
        self.reshape();
        self.changed();
    }

    #[qslot]
    fn set_filter(&mut self, filter: String) {
        if self.filter != filter {
            self.filter = filter;
            self.reshape();
            self.changed();
        }
    }

    /// The keys of the folded folders the row `name` is hidden under now,
    /// outermost first (`folded_over`): each one `toggleFolder` opens.
    #[qslot]
    fn folds_over(&self, name: String) -> Vec<String> {
        self.folded_over(&name)
    }

    /// Opens/closes one folder row (`flip_folder`).
    #[qslot]
    fn toggle_folder(&mut self, key: String) {
        self.flip_folder(key);
        self.reshape();
        self.changed();
    }

    /// Turns what `name` goes by — a row (`NavItemDelegate.fullName`), a
    /// folder with everything in it, or with no name the whole section — the
    /// other way on the graph (`hub::toggle_hiding`). The rows are drawn
    /// again at the hub's word of it, as every other list's are.
    #[qslot]
    fn toggle_graph(&mut self, name: String, folder: bool) {
        if let Some(key) = self.graph_key(&name, folder) {
            let listed: Vec<String> = self.graph_keys().collect();
            crate::hub::toggle_hiding(self.tab_id, &key, &listed);
        }
    }

    /// What the eye of `name` says ([`Role::GraphEye`]), the names as in
    /// `toggle_graph` — for a menu raised on it wherever it is drawn, a
    /// graph chip, which has no eye, included.
    #[qslot]
    fn graph_eye_of(&self, name: String, folder: bool) -> String {
        self.graph_eye(&name, folder).to_string()
    }

    /// `NavSectionModel::hidden_key` of the row `name`; empty for none.
    #[qslot]
    fn hidden_key_of(&self, name: String) -> String {
        self.hidden_key(&name).unwrap_or_default()
    }

    /// Switches the worktree list between tree and flat-path display.
    #[qslot]
    fn set_tree_view(&mut self, tree: bool) {
        if self.tree_view == tree {
            return;
        }
        self.tree_view = tree;
        self.reshape();
        self.changed();
    }

    /// Rows on screen, as `shownRows` counts them.
    #[qslot]
    fn shown(&self) -> i32 {
        self.shown_rows() as i32
    }

    /// Commit id of the ref with this name; empty when there is none. The
    /// ref sections answer through the snapshot's name index (tens of
    /// thousands of rows); the rest are short lists.
    #[qslot]
    pub(super) fn oid_of_name(&self, name: String) -> String {
        match &self.all {
            Source::Locals(_) | Source::Remotes(_) => {
                crate::encode::oid_text(self.all.branch_named(&name).map(|branch| branch.oid))
            }
            Source::Tags(_) => {
                crate::encode::oid_text(self.all.tag_named(&name).map(|tag| tag.oid))
            }
            _ => self.told(Role::Name, &name, Role::OidHex),
        }
    }

    /// The name the local branch once called `name` answers to now, renamed
    /// while the window stood (`RefsSnapshot::renamed_to`) — what a menu standing on the old
    /// name follows; empty where it was not. Asked of the branches section.
    #[qslot]
    pub(super) fn renamed_to(&self, name: String) -> String {
        match &self.all {
            Source::Locals(snapshot) => snapshot.renamed_to(&name).unwrap_or_default().to_string(),
            _ => String::new(),
        }
    }

    /// Whether `remote` already has a branch called `name` — asked of the
    /// remotes section before a push onto a name taken there would move
    /// somebody else's branch, and by the GitHub links, which point only at
    /// what the remote has.
    #[qslot]
    pub(super) fn has_remote_branch(&self, remote: String, name: String) -> bool {
        let far = platitude_core::remote::RemoteBranch {
            remote,
            branch: name,
        };
        !self.oid_of_name(far.to_string()).is_empty()
    }

    /// Why git would not take `name` for a new branch or tag beside the
    /// ones this section holds — taken, a folder of another or under one,
    /// another's in letter case only where the refs are `files`
    /// (`RepoTab.refsAsFiles`) — `undefined` where nothing is in the way.
    /// `except` is the ref being renamed, out of its own way. Asked per
    /// keystroke: a few binary searches, whatever the number of refs.
    #[qslot]
    fn name_clash(&self, name: String, except: String, files: bool) -> Optional<NameClashed> {
        Optional::new(
            self.all
                .name_clash(&name, &except, files)
                .map(NameClashed::from),
        )
    }

    /// Why `remote` would not take a branch called `name` beside the ones
    /// this section lists of it — taken there, a folder of one or under
    /// one, `with` the row in the way (`origin/feature`) — `undefined`
    /// where nothing is. `except` is the remote branch being replaced, by
    /// its name over there, out of the way of its own name unchanged only.
    /// Asked of the remotes section per keystroke by a remote row's rename
    /// box: a few binary searches, whatever the number of rows.
    #[qslot]
    pub(super) fn remote_clash(
        &self,
        remote: String,
        name: String,
        except: String,
    ) -> Optional<NameClashed> {
        Optional::new(
            self.all
                .remote_clash(&remote, &name, &except)
                .map(NameClashed::from),
        )
    }

    /// The branches `remote` carries here, by the name half alone — what
    /// the upstream question offers (`Source::branches_on`). Empty for
    /// every section but the remotes; the whole section, whatever the
    /// sidebar filters to.
    #[qslot]
    pub(super) fn branches_on(&self, remote: String) -> Vec<String> {
        self.all
            .branches_on(&remote)
            .into_iter()
            .map(str::to_string)
            .collect()
    }

    /// The commits `remote`'s branches stand on here, as hex — what a menu
    /// asks which remotes have a commit with (`GraphModel.remotesHolding`).
    /// Empty for every section but the remotes.
    #[qslot]
    pub(super) fn tips_on(&self, remote: String) -> Vec<String> {
        self.all
            .tips_on(&remote)
            .iter()
            .map(platitude_core::Oid::to_hex)
            .collect()
    }

    /// One card of the operation panel's branch nest: the rows filed
    /// directly under `path`, the top for an empty one (`level_rows`). Read
    /// as each card opens (デザイン規約 §メニュー).
    #[qslot]
    fn card_level(&self, path: String) -> CardRows {
        CardRows::new(self.level_rows(&path))
    }

    /// The operation panel's WORKTREE card (`worktree_rows`), read as it opens
    /// (デザイン規約 §メニュー).
    #[qslot]
    fn worktree_card(&self) -> WorktreeRows {
        WorktreeRows::new(self.worktree_rows())
    }

    /// The worktree at `path` as its row says it (`worktree_of`) — asked by
    /// the press and the menu that weigh a worktree row by its path; a
    /// menu's WORKTREE card reads the same off its row's lead (`leadOf`).
    /// `undefined` for a path not listed, or listed as going.
    #[qslot]
    fn worktree_facts(&self, path: String) -> Optional<WorktreeRow> {
        Optional::new(self.worktree_of(&path))
    }

    /// How the worktree at `path` goes by from elsewhere and whether it is
    /// the repository's own (`called_worktree`) — read as a write is asked,
    /// a name box weighs a hold and the discard log words a worktree. A
    /// menu reads the same off its row's lead (`leadOf`).
    #[qslot]
    fn worktree_name(&self, path: String) -> One<super::WorktreeName> {
        One::new(self.called_worktree(&path))
    }

    /// Where a new worktree for `branch` would be made and whether git would
    /// make it there (`new_worktree`) — what `Create worktree here…`'s box
    /// stands on, asked per keystroke; a menu's `worktree add` row reads
    /// the same off its row's lead (`leadOf`). `undefined` before the listing
    /// names the repository's own worktree.
    #[qslot]
    fn new_worktree_for(&self, branch: String) -> Optional<NewWorktree> {
        Optional::new(self.new_worktree(&branch))
    }

    /// Where the worktree at `path` would go renamed `name`, and what is in
    /// the way there (`renamed_worktree`) — what a worktree's name box stands
    /// on. `undefined` for a name that is not one folder's.
    #[qslot]
    fn renamed_worktree_for(&self, path: String, name: String) -> Optional<NewWorktree> {
        Optional::new(self.renamed_worktree(&path, &name))
    }

    /// The path of the worktree with no branch that a chip on the graph
    /// names by its folder: `name` standing on `head` (`worktree_standing`);
    /// empty where none does.
    #[qslot]
    fn worktree_at(&self, name: String, head: String) -> String {
        self.worktree_standing(&name, &head)
    }

    /// Which row on show this ref sits on; -1 when it is on none. What a
    /// list asks before scrolling to a row nobody clicked on. Asked here:
    /// walking `nameAt` from QML crosses the bridge once per ref.
    #[qslot]
    fn row_of_name(&self, name: String) -> i32 {
        self.row_of(&name)
    }

    /// What branch `name` is measured against, wherever it stands
    /// ([`UpstreamReading`]) — the line an opened row and a chip's card
    /// name it on (`NavFacts.readingOf`), and the commit a press on it
    /// goes to. Off the same `BranchItem` the row's badge is drawn from
    /// (`Role::Bucket`), so the two cannot disagree. `undefined` where it
    /// is measured against nothing, for a name this section does not list,
    /// and for every section but the branches.
    ///
    /// The configured upstream only, never a remote branch of the same name
    /// (user decision — ask before changing): a fallback would seat the
    /// delete table's remote rows on a branch with no upstream (`topic-a`).
    #[qslot]
    fn reading_of(&self, name: String) -> Optional<UpstreamReading> {
        Optional::new(self.all.branch_named(&name).and_then(UpstreamReading::of))
    }

    /// The other way round: the local branch measured against this
    /// remote-tracking ref (`BranchItem::tracked_by`). Empty where
    /// nothing here names it, and for every section but the remotes.
    /// What a remote row's opened lines lead with (デザイン規約
    /// §左メニューの所作); the counts beside it ride the row (`Role::Counts`).
    #[qslot]
    pub(super) fn tracked_by(&self, name: String) -> String {
        self.all
            .branch_named(&name)
            .map(|branch| branch.tracked_by.as_str().to_string())
            .unwrap_or_default()
    }

    /// The remote branch a rename of this branch asks about
    /// (デザイン規約 §手元の改名の後のリモート): the one it is measured
    /// against, listed or gone from the list — the question says which
    /// (`RenameCarryFlow.gone`). Empty where it is measured against a
    /// branch here or against nothing, and for every section but the
    /// branches.
    ///
    /// A gone one is asked about only where a configured remote owns the
    /// name (`remote::Owners::branch_of`, the reading the answer's write
    /// takes): an upstream fetched outside the remote branches is out of
    /// the list as well (`BranchItem::upstream_gone` is "no row answers",
    /// not git's `[gone]`) and is there all the same — the answer would
    /// write a setting over one that works.
    #[qslot]
    pub(super) fn upstream_to_carry(&self, name: String) -> String {
        let Some(branch) = self
            .all
            .branch_named(&name)
            .filter(|branch| !branch.upstream_here)
        else {
            return String::new();
        };
        let listed = branch.upstream.as_str();
        if !listed.is_empty() {
            return listed.to_string();
        }
        let gone = branch.upstream_gone.as_str();
        if self
            .all
            .owners()
            .is_some_and(|owners| owners.branch_of(gone).is_some())
        {
            gone.to_string()
        } else {
            String::new()
        }
    }

    /// The record the card of the row `name` of `kind` stands on
    /// (`CardRecord`, `card_record`), read as the menu opens and as it
    /// stands again and handed on whole to `GitFacts.menuOn`; none on a
    /// row with no card. `against` is the remote this window's tag rows
    /// act on, `aim` one the reader named on its own (`tag_aim_at`) or
    /// empty. Every refs section holds the one snapshot, so any of them
    /// answers.
    #[qslot]
    pub(super) fn card_of(
        &self,
        kind: String,
        name: String,
        against: String,
        aim: String,
    ) -> Optional<CardRecord> {
        Optional::new(self.card_record(&kind, &name, against, &aim))
    }

    /// How far the branch of this name stands from what it reads, as of
    /// the last fetch — the pair its own row draws (`models::nav::field` の
    /// `Role::Counts`). Zero where level, untracked, or not in this section.
    ///
    /// For rows naming somebody else's branch, e.g. a worktree's
    /// (デザイン規約 §左メニューの所作). A slot, not a role: only this
    /// section can answer for a name (the worktrees' own source has no
    /// `branch_named`), so it is read once as the row opens and a fetch
    /// landing meanwhile does not move it. Every other row's pair is its
    /// own role.
    #[qslot]
    pub(super) fn counts_of(&self, name: String) -> One<platitude_core::AheadBehind> {
        One::new(
            self.all
                .branch_named(&name)
                .map(|branch| branch.counts)
                .unwrap_or_default(),
        )
    }

    /// Which sides the tag with this name stands on — `here` / `remote` /
    /// `both`, empty when this section holds no such row
    /// (`platitude_core::offers::TagSides`). A tag has no namespace, so
    /// one row carries both sides, and `tag --delete` / `push --delete`
    /// each need one of them.
    #[qslot]
    pub(super) fn tag_sides(&self, name: String) -> String {
        if name.is_empty() || self.section != "tags" {
            return String::new();
        }
        self.all
            .tag_named(&name)
            .map_or("", |tag| tag.sides().word())
            .to_string()
    }

    /// Where `remote` carries this tag when that is not where this
    /// repository has it; empty when they agree or that remote has never
    /// been heard to carry the name. Asked of the tags section.
    ///
    /// Decides the menu's push row as it opens: a plain push to a name the
    /// remote has elsewhere is refused, so the row becomes the leased
    /// overwrite pinned to this commit (デザイン規約 §相手の履歴を置き換える).
    #[qslot]
    pub(super) fn remote_tag_drift(&self, remote: String, name: String) -> String {
        if name.is_empty() || remote.is_empty() {
            return String::new();
        }
        self.all.tag_drift(platitude_core::remote::RemoteTagRef {
            remote: &remote,
            tag: &name,
        })
    }

    /// The commit (hex) `remote` is left carrying the tag `from` on once the
    /// one here is called `to`, read ahead of the rename or behind it
    /// (`RefsSnapshot::tag_left_on`); empty where a rename leaves nothing
    /// there to ask about, and for every section but the tags.
    #[qslot]
    pub(super) fn tag_left_on(&self, remote: String, from: String, to: String) -> String {
        match &self.all {
            Source::Tags(snapshot) => {
                crate::encode::oid_text(snapshot.tag_left_on(&remote, &from, &to))
            }
            _ => String::new(),
        }
    }

    /// Whether the reading of this tag standing on `oid` (hex) stands
    /// apart from the right one (`RefsSnapshot::tag_apart_at` — `against`
    /// decides where it carries the name, else the remotes by agreeing) —
    /// the copy here asked with its own commit (an open TAGS row), a graph
    /// row's reading with that row's (the card a chip unfolds into). False
    /// where no remote carries the name, and for an `oid` that is no commit
    /// id. Asked of the tags section.
    ///
    /// The one test behind every holder that wears the warning
    /// (デザイン規約 §左メニューの所作), the copy here included — the same one
    /// `tag_remotes` marks its carriers by, so the two agree whatever
    /// `against` is.
    #[qslot]
    pub(super) fn tag_apart_at(&self, name: String, oid: String, against: String) -> bool {
        if name.is_empty() || self.section != "tags" {
            return false;
        }
        let Some(commit) = crate::encode::oid_arg(&oid) else {
            return false;
        };
        self.all.tag_apart_at(&name, commit, &against)
    }

    /// Who the right reading of this tag belongs to, as the sentence of a
    /// holder apart from it names them — `against` where it carries the
    /// name, else every remote agreeing on one commit (`fork, mirror`).
    /// Empty where the remotes disagree and none of them decides, and
    /// before the remotes are read. Asked of the tags section.
    #[qslot]
    pub(super) fn tag_weighed_against(&self, name: String, against: String) -> String {
        if name.is_empty() || self.section != "tags" {
            return String::new();
        }
        self.all.tag_weighed_against(&name, &against)
    }

    /// What a menu's `push` row on this branch stands on, read as the menu
    /// opens and as it stands again (`RefsSnapshot::branch_push`): the
    /// toolbar's reading for a branch the worktree is not on — `tree` is
    /// where it stands, handed on as `GitFacts.menuOn` takes it —
    /// on a tab that is `open`. `fallback` is where a branch marked nowhere
    /// and tracking nothing goes (`RepoTab.defaultRemote`). Asked of the
    /// branches section.
    #[qslot]
    pub(super) fn branch_push_facts(
        &self,
        name: String,
        fallback: String,
        open: bool,
        tree: crate::encode::Standing,
    ) -> One<crate::encode::PushRecord> {
        One::new(self.all.branch_push(&name, &fallback, open, &tree))
    }

    /// What the toolbar's push stands on (`RefsSnapshot::head_push`): the
    /// push of the branch HEAD is on — the model's own record handed on as
    /// it was read (`WorktreeModel.headPush`; QML builds none) — read
    /// against this section's snapshot, the remotes' names and the commit
    /// an overwrite leases to as the remote branches list it: the hand a
    /// branch's row leases by too (`branchPushFacts`). A binding that asks
    /// follows `refsRevision`. Asked of the remotes section.
    #[qslot]
    pub(super) fn head_push_facts(
        &self,
        head: One<platitude_core::remote::HeadPush>,
        fallback: String,
        open: bool,
    ) -> One<crate::encode::PushRecord> {
        One::new(self.all.head_push(&head, &fallback, open))
    }

    /// The one remote a chip of this tag at `oid` (hex) draws the reading
    /// of — so a menu opened on that chip names it on its own. Empty for
    /// the copy here, for a reading several remotes share, and for an
    /// `oid` that is no commit id. Asked of the tags section.
    #[qslot]
    pub(super) fn tag_aim_at(&self, name: String, oid: String) -> String {
        if name.is_empty() || self.section != "tags" {
            return String::new();
        }
        let Some(commit) = crate::encode::oid_arg(&oid) else {
            return String::new();
        };
        self.all.tag_aim_at(&name, commit)
    }

    /// The remotes carrying this tag, one record each in name order
    /// (`TagCarrier`) — what the row opens on (デザイン規約 §左メニューの所作).
    /// Empty where no remote has the name, and until a fetch has been
    /// through (`remote::tags::list_tags`). Asked of the tags section.
    ///
    /// `apart` is read against the right reading, which `against` — the
    /// remote this window's tag rows act on (`RepoTab.defaultRemote`;
    /// `RefTagMenu`'s push row) — decides where it carries the name, and
    /// the remotes by agreeing where it does not; never the copy here: a
    /// local tag that is itself the odd one out would put the mark on
    /// everybody else.
    #[qslot]
    pub(super) fn tag_remotes(&self, name: String, against: String) -> TagCarriers {
        if name.is_empty() || self.section != "tags" {
            return TagCarriers::default();
        }
        TagCarriers::new(
            self.all
                .tag_carriers(&name, &against)
                .into_iter()
                .map(|(remote, apart)| TagCarrier {
                    remote: remote.to_string(),
                    apart,
                })
                .collect(),
        )
    }

    /// The other worktree holding this branch, by the path git lists
    /// it under; empty when no other one has it out.
    ///
    /// git refuses to switch to or delete a branch another worktree has
    /// checked out, locked or not (a lock stops only `worktree remove` /
    /// `move`), so the rows that would try ask this first.
    ///
    /// Held to the worktrees section: a file row keeps its bucket name in
    /// the slot a worktree row keeps its branch in.
    #[qslot]
    pub(super) fn worktree_holding(&self, branch: String) -> String {
        self.worktree_with(&branch)
    }

    /// What the refs say of the row `full` of `kind` beside its own words
    /// (`RowReach`, `row_reach`): the local branch it lands on and whether
    /// that one is there, whose the reading it reaches over there is, and
    /// the commit a remote row shows — handed on whole to `leadOf`. Asked of
    /// the remotes section for a remote row and of the branches section for
    /// a local branch (its upstream); nothing for any other.
    #[qslot]
    pub(super) fn reach_of(&self, kind: String, full: String) -> One<RowReach> {
        One::new(self.row_reach(&kind, &full))
    }

    /// A ref's row as its menu asks core about it (`RowLead`): the row's
    /// two words and what the refs say of it (`reach`, `reachOf`'s answer),
    /// the worktree a press on it opens — the one holding a branch or a
    /// remote branch's local one, or a worktree on no branch itself, unless
    /// the tab stands in it —, the worktree its WORKTREE card stands on, and
    /// whether new worktrees have a place.
    /// `opened` is the worktree the menu was opened on (a WORKTREES row's
    /// path), which its WORKTREE card stands on, empty for none. Read as a
    /// menu opens and as it stands again, or as a press on a ref is
    /// weighed, and handed on whole to `GitFacts.menuOn` / `switchMove`.
    /// Asked of the worktrees section.
    #[qslot]
    pub(super) fn lead_of(
        &self,
        kind: String,
        full: String,
        reach: One<RowReach>,
        opened: String,
    ) -> One<RowLead> {
        One::new(self.row_lead(&kind, &full, (*reach).clone(), &opened))
    }

    /// The remotes that fetch into the reading the row `full` of `kind`
    /// reaches over there, by name — who the words for a reading two
    /// remotes fetch into name (`Words.menuWhy`'s `shared`). Asked as
    /// [`Self::reach_of`] is; none on any other kind.
    #[qslot]
    pub(super) fn fetched_by(&self, kind: String, full: String) -> Vec<String> {
        self.fetchers_of(&kind, &full)
            .into_iter()
            .map(str::to_string)
            .collect()
    }

    /// The ref over there the reading the row `full` of `kind` reaches is
    /// fetched from (`refs/pull/12/head`), on its one remote — what the
    /// words for a reading fetched from no branch name (`Words.menuWhy`'s
    /// `branchless`). Asked as [`Self::reach_of`] is; empty where no one
    /// remote fetches into it.
    #[qslot]
    pub(super) fn fetched_from(&self, kind: String, full: String) -> String {
        self.fetched_from_of(&kind, &full).unwrap_or_default()
    }

    /// Why the row `full` of `kind` has no branch over there to rename by
    /// the gesture (`menu::Why::branch_there`), by the menu's word; empty
    /// where it has one, and on any other kind. Asked of the remotes
    /// section (`NavItemDelegate.renameNames`, `RepoPage.startRename`).
    #[qslot]
    pub(super) fn branch_there_why(&self, kind: String, full: String) -> String {
        if kind != "remote" {
            return String::new();
        }
        platitude_core::menu::Why::branch_there(self.owning_of(&kind, &full))
            .map(|why| why.word().to_string())
            .unwrap_or_default()
    }

    /// The worktree a stopped rebase or bisect holds this branch in —
    /// this window's own too — `undefined` where none does. git renames no
    /// such branch, from any worktree (builtin/branch.c
    /// `reject_rebase_or_bisect_branch`), so the name box asks this first.
    ///
    /// Held to the worktrees section, as [`Self::worktree_holding`] is.
    #[qslot]
    pub(super) fn held_by_operation(&self, branch: String) -> Optional<super::HeldMark> {
        Optional::new(self.held_by_operation_of(&branch))
    }

    /// Where the worktree at `path` is standing — the HEAD git listed
    /// with the entry, as hex; empty for a path this listing does not hold,
    /// for a bare entry, and for a worktree with no commits yet.
    ///
    /// By path, not name: two worktrees can share a leaf name under different
    /// parents (`RepoPage.carriedPath`). What the page lands on when the
    /// worktree it was reading commits (`settleCarriedAfterPass`).
    #[qslot]
    pub(super) fn head_of_worktree(&self, path: String) -> String {
        self.told(Role::Full, &path, Role::OidHex)
    }

    /// The commit the row known by `full` stands on, as hex; empty for a
    /// name this listing does not hold, whatever the filter. A stash is
    /// known by its commit, so this is whether the entry is still listed —
    /// what a menu and the details pane's band standing on it ask after a
    /// read (`RefRowMenu.oidNow`, `RepoPage.onStashesSettled`).
    #[qslot]
    fn oid_of_full(&self, full: String) -> String {
        self.told(Role::Full, &full, Role::OidHex)
    }

    /// Whether the section lists a row by `name`, as the row's key names it
    /// (`NavList.keyOf`: a ref by its full name, a stash by its commit, a
    /// worktree by its path), whatever the filter and the folds hide — what
    /// a name box asks of its own row after a read
    /// (`SidebarRowGestures.closeGoneBox`).
    #[qslot]
    fn lists(&self, name: String) -> bool {
        self.all.lists(&name)
    }

    /// What one row shows, and what git knows it by (empty out of range) —
    /// how automation reaches a row, roles being visible only to a delegate.
    #[qslot]
    pub(super) fn name_at(&self, row: i32) -> String {
        self.shows(row, Role::Name)
    }

    #[qslot]
    fn full_at(&self, row: i32) -> String {
        self.shows(row, Role::Full)
    }

    /// The file row at `row` keyed the way the WIP pane holds its choice
    /// — `<bucket>:<path>`, empty for a folder row and past the end. How
    /// the choice reaches rows with no delegate built
    /// ([`NavSectionModel::file_key`]).
    #[qslot]
    fn file_key_at(&self, row: i32) -> String {
        usize::try_from(row)
            .map(|at| self.file_key(at))
            .unwrap_or_default()
    }

    /// The other way round: what the row known by this name shows — for a
    /// stash, known by its commit, its message, which a pop reads while the
    /// entry is still there. Asked of every entry, whatever the filter.
    #[qslot]
    fn name_of_full(&self, full: String) -> String {
        self.told(Role::Full, &full, Role::Name)
    }

    /// A remote-tracking name (`origin/main`) as the remote and the branch
    /// over there (`far_side_of`). Asked of the remotes section, which holds
    /// the owners the writes read the row by.
    #[qslot]
    fn remote_branch_of(&self, full: String) -> One<RemoteBranch> {
        One::new(self.far_side_of(full))
    }

    /// The remote and the branch over there the question of branch `name`'s
    /// place opens on, its first push's (`PublishFlow.startPublishAsk`) and
    /// its upstream's (`UpstreamFlow.startAsk`) alike
    /// (`place_first_asked`): `upstream` — the remote branch it is configured
    /// for, fetched or not, empty for none — on the remote here that owns the
    /// name, by its refspec (a remote's own name may contain `/`), and else
    /// `fallback` (`RepoTab.defaultRemote`) under `name` itself: with no
    /// upstream, and with one no remote here owns, which neither question's
    /// chooser holds. Asked of the remotes section.
    #[qslot]
    pub(super) fn question_opens_on(
        &self,
        upstream: String,
        fallback: String,
        name: String,
    ) -> One<RemoteBranch> {
        One::new(self.place_first_asked(&upstream, fallback, name))
    }

    /// The name a branch called `name` is listed under on the remote the
    /// row `full` is on (`origin/main`, `renamed` → `origin/renamed`) — the
    /// new side a replace, or a rename carried over, shows and checks
    /// before the write that sends it there reads the row the same way
    /// (`listed_beside`). `""` where no one remote owns `full`.
    #[qslot]
    fn remote_ref_beside(&self, full: String, name: String) -> String {
        self.listed_beside(&full, &name)
    }

    /// The name branch `name` goes by on `remote`, for its page there
    /// (`branch_name_on`): a local branch (`kind` `branch`) by the name of
    /// the remote branch it is measured against (`upstream`) on that one's
    /// remote, else by its own; a remote branch (`kind` `remote`, `name`
    /// whole, as `upstream/main`) by its name on its own remote.
    #[qslot]
    fn github_branch_name(
        &self,
        kind: String,
        name: String,
        upstream: String,
        remote: String,
    ) -> String {
        self.branch_name_on(&kind, &name, &upstream, &remote)
    }

    /// The two stage letters git reports for a worktree path (`UU`,
    /// `DU`, …); empty for any path that is not in this section. By path,
    /// all the diff pane holds: a conflict git prints no patch for is
    /// described by what the two sides did.
    #[qslot]
    pub(super) fn change_of(&self, path: String) -> String {
        self.told(Role::Full, &path, Role::Change)
    }

    /// Which bucket holds a path now. Asked after a write has moved it,
    /// when it sits in exactly one of them.
    #[qslot]
    fn bucket_of(&self, path: String) -> String {
        self.told(Role::Full, &path, Role::Bucket)
    }

    /// Whether `bucket` still holds `path` (see [`Self::holds`]).
    #[qslot]
    fn holds_path(&self, bucket: String, path: String) -> bool {
        self.holds(&bucket, &path)
    }

    /// The row beside `path` under the same heading, as `<bucket>:<path>`,
    /// past the rows a stage press still reaches (see
    /// [`Self::beside_past_presses`]): where the page moves the open diff
    /// when its file leaves the side it was read on
    /// (`RepoPage.followEmptySide`).
    #[qslot]
    fn beside_path(&self, bucket: String, path: String) -> String {
        self.beside_past_presses(&bucket, &path)
    }

    /// The file row the arrows land on, `way` steps from `path` in `bucket`
    /// (see [`Self::step`]). What the file list's own arrows walk.
    #[qslot]
    fn step_file(&self, bucket: String, path: String, way: i32) -> Landed {
        self.step(&bucket, &path, way)
    }

    /// Which row on screen this list is showing `path` in `bucket` on; -1
    /// when it is showing it on none (see [`Self::row_of_file`]). How the
    /// pane's walk tells which of its bucket lists it is standing in.
    #[qslot]
    fn row_of_file_in(&self, bucket: String, path: String) -> i32 {
        self.row_of_file(&bucket, &path)
    }

    /// The file row at the end of this list a walk going `way` comes in by
    /// (see [`Self::edge`]). What the arrows land on when they cross out of
    /// the bucket above or below.
    #[qslot]
    fn edge_file(&self, way: i32) -> Landed {
        self.edge(way)
    }

    /// Where a renamed file came from, by path — whole, since a rename's
    /// diff names both sides. A headless run has only the path, and the
    /// destination alone reads to git as a file out of nowhere.
    ///
    /// The first row of that path naming a source: a renamed-then-edited
    /// file has a row on each side, and only the staged one knows.
    #[qslot]
    fn orig_of(&self, path: String) -> String {
        self.orig_path_of(&path)
    }
}
qml_register!(NavSectionModel, "NavSectionModel", singleton = false);
