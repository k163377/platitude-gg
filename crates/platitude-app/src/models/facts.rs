//! Pure rules QML asks by value: every slot reads only its arguments (the
//! exception app-ui.md grants the `GitFacts` singleton), so a slot that
//! reads state has no place here.
//!
//! Adding an argument to a slot means counting every QML caller
//! (`grep -rn "<slotName>" --include=*.qml`): nothing type-checks the
//! call, and a call one argument short leaves the single line
//! `Error: Insufficient arguments` and kills the calling function there.

use platitude_core::footprint::Footprint;
use std::ops::RangeInclusive;

use platitude_core::menu;
use platitude_core::offers::{FarSide, TreeStanding, UpstreamPlace};
use platitude_core::remote::{PushStanding, RemoteBranch};
use platitude_core::stash::StashStanding;
use qtbridge::qobject;
use qtbridge::qtbridge_type_lib::QVariantMap;

use super::qml_register;
use crate::encode::{
    Chips, Fields, Mates, MenuAnswer, One, Optional, PushRecord, Record, Routing, field,
};
use crate::models::graph::RowKey;
use crate::models::nav::{CardRecord, RowLead};

/// The singleton every QML file can ask a rule of without wiring a model
/// through.
#[derive(Default)]
pub struct GitFacts;

#[qobject(ConvertToCamelCase, NoQmlElement)]
impl GitFacts {
    /// How many hex characters the find bar needs before it reads a line as
    /// an object name (`find::MIN_OID_PREFIX`) — the number its hint says.
    #[qslot]
    fn oid_floor(&self) -> i32 {
        platitude_core::find::MIN_OID_PREFIX as i32
    }

    /// The key of the row a commit stands on (`GraphModel.rowOfKey`), for a
    /// landing named only by its id; `undefined` for a string that is no id.
    #[qslot]
    fn commit_key(&self, oid_hex: String) -> Optional<RowKey> {
        Optional::new(crate::encode::oid_arg(&oid_hex).map(RowKey::Commit))
    }

    /// The key of this window's uncommitted row. `Optional` though always
    /// there, as the other keys: `One` answers a record that does not read
    /// with its default, and no key is one — a key that does not read names
    /// no row.
    #[qslot]
    fn here_key(&self) -> Optional<RowKey> {
        Optional::some(RowKey::Here)
    }

    /// The key of another worktree's uncommitted row, by its path as git
    /// printed it (`GraphModel.carriedAt`'s `path`); `undefined` for none.
    #[qslot]
    fn worktree_key(&self, path: String) -> Optional<RowKey> {
        Optional::new(crate::encode::optional_text(path).map(RowKey::Other))
    }

    /// What a click on a graph row is a click on, by the row's commit and
    /// the key of the chip it draws first, "" for none
    /// (`encode::row_click_key`).
    #[qslot]
    fn row_click_key(&self, oid_hex: String, chip_key: String) -> String {
        crate::encode::row_click_key(&oid_hex, &chip_key)
    }

    /// Whether the discard log's filter line is in any of the words an
    /// entry shows (`encode::shown_matches`).
    #[qslot]
    fn shown_matches(&self, shown: Vec<String>, line: String) -> bool {
        crate::encode::shown_matches(&shown, &line)
    }

    /// Whether a discard of `paths` leaves something the discard record does
    /// not keep — no record before the first commit, and a path the status
    /// names `not_copied` is left out of the copy
    /// (`discards::recorded_whole`). Such a discard is held in `danger`, the
    /// rest in `warning` (デザイン規約 §回数押し).
    #[qslot]
    fn discard_unrecorded(
        &self,
        unborn: bool,
        not_copied: Vec<String>,
        paths: Vec<String>,
    ) -> bool {
        !platitude_core::discards::recorded_whole(unborn, &not_copied, &paths)
    }

    /// `chips` less the ones `gone` names by key — asked where the chips are
    /// drawn (`GraphRowDelegate`, `GraphHeadPin`), not by a role: the rows
    /// are lent out (`QListModel::get`), and `GraphRowItem` is at its
    /// 15-field cap.
    #[qslot]
    fn chips_shown(&self, chips: Chips, gone: Vec<String>) -> Chips {
        crate::encode::chips_shown(&chips, &gone)
    }

    /// The ref kind a chip's word names: `branch` / `remote` / `tag`, or
    /// `""` for the two markers, which name nothing to act on.
    #[qslot]
    fn ref_kind(&self, kind: String) -> String {
        crate::encode::ref_kind_word(&kind).to_string()
    }

    /// What a right-click on a chip of that word aims the menu at, and what a
    /// spaced second click renames: the ref kinds, and `worktree` for the
    /// chip of a worktree with no branch (named by its folder) — a worktree
    /// has a menu (its WORKTREE card) and a folder to rename
    /// (`worktree_rename`), where it is no ref to switch to (`ref_kind`). `""`
    /// for the detached HEAD.
    #[qslot]
    fn named_kind(&self, kind: String) -> String {
        crate::encode::named_kind_word(&kind).to_string()
    }

    /// Whether a row or a chip of the kind `kind` names a branch, local or
    /// remote (`RefKind::names_branch`); no other word does.
    #[qslot]
    fn names_branch(&self, kind: String) -> bool {
        platitude_core::offers::RefKind::from_word(&kind)
            .is_some_and(platitude_core::offers::RefKind::names_branch)
    }

    /// What the spaced second click does on a worktree on no branch
    /// (`offers::worktree_rename`): `box`, `locked`, `gone`, or empty for
    /// nothing. `state` is the worktree's row word, as above.
    #[qslot]
    fn worktree_rename(&self, state: String) -> String {
        platitude_core::offers::worktree_rename(
            state == crate::models::nav::MAIN,
            state == crate::models::nav::LOCKED,
            state == crate::models::nav::PRUNABLE,
        )
        .word()
        .to_string()
    }

    /// The name the branch `branch` on `remote` is listed under here
    /// (`origin/main`), spelled from the halves as they were picked
    /// (`RemoteBranch`'s `Display`) — never joined in QML.
    #[qslot]
    fn remote_branch_name(&self, remote: String, branch: String) -> String {
        RemoteBranch { remote, branch }.to_string()
    }

    /// What the right-click menu on a row of the left pane or the graph
    /// offers for one stand, read whole (`encode::MenuAnswer`): the rows its
    /// class has and why each is greyed — the menu's own and its cards'
    /// (`menu::lines`) —, and what a press on some of them sends: whether
    /// `switch` asks first and how `worktree add` takes the branch out
    /// (`menu::Subject`), where the branch's upstream stands
    /// (`offers::upstream_place`) and what `pull` runs
    /// (`menu::pull_runs`). Asked as the menu opens and as
    /// it stands again, never by a binding (app-ui.md「メニューは `AppMenu`
    /// 系で書く」), by both entrances through one part (`RefMenuFacts`).
    ///
    /// `seen` is which row was right-clicked, by its entrance's word
    /// (`menu::Seen::from_word`): a word it is not answers no rows.
    ///
    /// `tree` is the model's own record handed on as it was read, whole:
    /// `WorktreeModel.reading` as the menu stood on it — the model's, or the
    /// one kept while a command is out (`RepoPage.treeAtAsk`). The rows read
    /// its standing, and what a drop or `--hard` takes beyond its words
    /// (`menu::Warn`) its counts. The other slots here that take a `tree`
    /// take a `TreeStanding`: `WorktreeModel.standing`, or the standing's
    /// part of a reading. QML builds none: a map short of a field reads as
    /// the default tree (no HEAD, nothing standing) with only a warning in
    /// the log (`encode::One`).
    ///
    /// `lead` is the row and where it leads, as the worktrees section
    /// answered it (`NavSectionModel.leadOf`) — the WORKTREE card's
    /// worktree, whether the tab stands in it and where the row's own
    /// branch would go out among them. `card` is the record the
    /// row's card stood on, handed on as it was read —
    /// `NavSectionModel.cardOf`: a branch's upstream on a branch's or a remote branch's
    /// row, a tag's menu on a tag's — and `undefined` on any other row, which
    /// reads nothing over there (`offers::FarSide`). The `pull` row reads
    /// the same record: on a local branch's row, its far side is the row's
    /// own. `local_listed`: the local branch the row lands on is there —
    /// a remote row whose local one is takes its way through that row.
    /// `reader` / `reader_counts`: on a remote row a local branch reads, that
    /// branch — the one its line names (`NavSectionModel.trackedBy`) — as
    /// its own row leads (`leadOf`) and the counts the row carries for it
    /// (`countsOf`), which its `pull` row reads (`menu::Reader`);
    /// `undefined` on any other.
    /// `oid_hex` is the row's commit, read as every object name is
    /// (`encode::oid_arg`): an empty or malformed one is a row with none.
    /// `history`: how the branch HEAD is on has that commit, as
    /// `GraphModel.historyOf` answered it (`menu::History::word`), empty
    /// where it cannot say.
    /// `push` is a branch's push as `NavSectionModel.branchPushFacts`
    /// answered it, `undefined` on any other row.
    /// `under` is what the writes the menu stands under may change, as
    /// `RepoTab.menuUnder` spells it (`Footprint::words`): a row it meets
    /// waits (`menu::Why::Running`). Every menu slot here takes it so.
    /// `parents` is how many the commit has, as `GraphModel.parentCount`
    /// answered it (`undefined` where it cannot say), `parent_parents` how
    /// many its first parent has, as `GraphModel.firstParentParents`
    /// answered it (`undefined` likewise), `shallow` where a shallow
    /// clone's history stops against it, as `GraphModel.shallowAt` answered
    /// it (`menu::Shallow::word`); `fast_forward` whether a merge
    /// or a rebase onto it only moves HEAD's branch forward, as
    /// `GraphModel.fastForwards` answered it (`yes` / `no`, empty where it
    /// cannot say or was not asked — `RefMenuFacts.stand` asks only where
    /// a person is missing); `author_missing` / `committer_missing` whether
    /// git has said it has no name or email for that person
    /// (`RepoTab.authorMissing` / `committerMissing` — false before the read
    /// lands and after it failed); `merge_commits` whether a merge into HEAD's branch makes a
    /// merge commit where it could fast-forward
    /// (`RepoTab.mergeMakesCommit`); `worktree_changed` whether the
    /// WORKTREE card's worktree holds uncommitted work, as its last reading
    /// found it (`GraphModel.carriesWork`).
    #[qslot]
    #[expect(
        clippy::too_many_arguments,
        reason = "one per record QML hands on whole"
    )]
    fn menu_on(
        &self,
        seen: String,
        oid_hex: String,
        history: String,
        open: bool,
        tree: crate::encode::Reading,
        lead: One<RowLead>,
        card: Optional<CardRecord>,
        local_listed: bool,
        reader: Optional<RowLead>,
        reader_counts: Optional<platitude_core::AheadBehind>,
        push: Optional<PushRecord>,
        under: Vec<String>,
        parents: Optional<i32>,
        parent_parents: Optional<i32>,
        shallow: String,
        fast_forward: String,
        author_missing: bool,
        committer_missing: bool,
        merge_commits: bool,
        worktree_changed: bool,
    ) -> One<MenuAnswer> {
        use platitude_core::offers;
        let Some(seen) = menu::Seen::from_word(&seen) else {
            return One::new(MenuAnswer::default());
        };
        let commit = crate::encode::oid_arg(&oid_hex);
        let far = card.as_ref().map_or(FarSide::Unread, CardRecord::far);
        let row = subject(
            seen,
            &lead,
            commit,
            menu::History::from_word(&history),
            open,
            &tree,
            far,
            local_listed,
            push.as_ref(),
            card.as_ref(),
            reader.as_ref().map(|lead| menu::Reader {
                branch: &lead.full,
                ahead: reader_counts.as_ref().map_or(0, |counts| counts.ahead),
                held: lead.leads == platitude_core::offers::Leads::Holder,
            }),
            RowAnswers {
                parents: parents.and_then(|count| u32::try_from(count).ok()),
                parent_parents: parent_parents.and_then(|count| u32::try_from(count).ok()),
                shallow: menu::Shallow::from_word(&shallow),
                fast_forward: match fast_forward.as_str() {
                    "yes" => Some(true),
                    "no" => Some(false),
                    _ => None,
                },
                identity: platitude_core::identity::Recordable {
                    author: !author_missing,
                    committer: !committer_missing,
                },
                merge_commits,
                worktree_changed,
            },
        );
        let facts = menu::Facts::of_subject(&row);
        let under = Footprint::from_words(&under);
        let lines = menu::lines(row.open, &menu::On::Ref(facts), &under).unwrap_or_default();
        let has = |wanted: menu::Row| lines.iter().any(|line| line.row == wanted);
        let upstream = match &*card {
            Some(CardRecord::Branch(upstream)) => {
                offers::upstream_place(&upstream.upstream, upstream.upstream_here, &tree.standing)
            }
            _ => UpstreamPlace::None,
        };
        One::new(MenuAnswer::new(
            &lines,
            row.switch_asks(),
            upstream,
            has(menu::Row::Pull).then(|| facts.pull_runs()),
            has(menu::Row::WorktreeAdd)
                .then(|| row.worktree_checkout())
                .flatten(),
        ))
    }

    /// Whether the worktree a WORKTREES row raised a menu on has left the
    /// branch `branch` the menu stands on (`menu::worktree_left`, read as
    /// the menu stands again — `RefRowMenu.standOn`): `present` whether the
    /// worktree listing still holds it, `out` the branch it has out — empty
    /// on none.
    #[qslot]
    fn worktree_left(&self, branch: String, present: bool, out: String) -> bool {
        let now = if !present {
            menu::WorktreeOut::Gone
        } else if out.is_empty() {
            menu::WorktreeOut::Detached
        } else {
            menu::WorktreeOut::Branch(&out)
        };
        menu::worktree_left(&branch, now)
    }

    /// What the right-click menu on another worktree's uncommitted row
    /// offers, read whole as `menuOn` is (`CommitMenuState.standCarried`):
    /// that worktree's door and its changes brought here, which a conflict
    /// on either side greys (`menu::On::Carried`). `tree` is the
    /// reading the menu stands on, whole — its `conflictCount` is this
    /// tree's; `conflicted_there` is the row's own count of that worktree's
    /// (`GraphModel.carriedAt`'s `tally`), as old as its last read.
    #[qslot]
    fn carried_menu(
        &self,
        open: bool,
        tree: crate::encode::Reading,
        conflicted_there: i32,
        under: Vec<String>,
    ) -> One<MenuAnswer> {
        let on = menu::On::Carried {
            conflicts_here: tree.conflict_count > 0,
            conflicts_there: conflicted_there > 0,
        };
        let lines = menu::lines(open, &on, &Footprint::from_words(&under)).unwrap_or_default();
        One::new(MenuAnswer::of_lines(&lines))
    }

    /// The right-click menu on the working tree pane's chosen files
    /// (`FileRowMenu`), read whole as it opens and as it stands again: the
    /// rows of every section the choice reaches and why each is greyed
    /// (`menu::lines`). `sections` is the section of each chosen row, in the
    /// pane's words (`Routing::of_word` — a word it is not chooses nothing);
    /// `tree` the reading the menu stands on, whole, as `carriedMenu`'s: a
    /// tree whose stash is not read yet greys every row as an opening tab
    /// does. `discard_stuck`: a chosen row's discard puts content back over
    /// a file needing Git LFS where git cannot run it, which git fails to
    /// restore and leaves deleted (`TreeReading::discard_stuck`);
    /// `stash_stuck`: a chosen path's stash meets one
    /// (`TreeReading::stash_stuck`). The tree's stash standing says the
    /// whole tree's push: past what greys every push (no commit, a
    /// conflict, nothing pending), the chosen paths' own is `stash_stuck`'s —
    /// `git stash push -- <paths>` takes nothing else.
    #[qslot]
    fn files_menu(
        &self,
        open: bool,
        sections: Vec<String>,
        tree: crate::encode::Reading,
        under: Vec<String>,
        discard_stuck: bool,
        stash_stuck: bool,
    ) -> One<MenuAnswer> {
        let routed: Vec<Routing> = sections
            .iter()
            .filter_map(|word| Routing::of_word(word))
            .collect();
        let Some(chosen) = menu::Chosen::of(
            routed.contains(&Routing::Conflicts),
            routed.iter().any(|routing| *routing != Routing::Conflicts),
        ) else {
            return One::new(MenuAnswer::default());
        };
        let standing = StashStanding::from_word(&tree.stash_standing);
        let stash = match standing {
            Some(StashStanding::LfsStuck | StashStanding::Ready) | None if stash_stuck => {
                StashStanding::LfsStuck
            }
            Some(StashStanding::LfsStuck | StashStanding::Ready) | None => StashStanding::Ready,
            Some(standing) => standing,
        };
        let on = menu::On::Files {
            chosen,
            stash,
            lfs_stuck: discard_stuck,
        };
        let under = Footprint::from_words(&under);
        let lines = menu::lines(open && standing.is_some(), &on, &under).unwrap_or_default();
        One::new(MenuAnswer::of_lines(&lines))
    }

    /// The menu on a remote's own row of REMOTES (`RemoteRowMenu`): where it
    /// is, the origin mark, greyed where both keys already name it
    /// (`menu::lines`), and the remote taken away. `marked_origin` is
    /// `RepoTab.markedOrigin`, empty where the keys name no one remote.
    #[qslot]
    fn remote_menu(
        &self,
        open: bool,
        remote: String,
        marked_origin: String,
        under: Vec<String>,
    ) -> One<MenuAnswer> {
        let marked = !remote.is_empty() && remote == marked_origin;
        let under = Footprint::from_words(&under);
        let lines = menu::lines(open, &menu::On::Remote { marked }, &under).unwrap_or_default();
        One::new(MenuAnswer::of_lines(&lines))
    }

    /// What the details pane's message boxes do with the commit on screen,
    /// in the word `RepoPage.messageEdit` branches on: `amend` where typing
    /// lands, `stash` / `not-head` / `standing` where it does not, `""` with
    /// no message on screen; `stash`: the commit on screen is a stash's.
    /// Asked as a live binding, not at open: the boxes stay open while HEAD
    /// moves, and must stop taking typing then.
    // The binding follows `tree` through the model's property
    // (`WorktreeModel.standing`, one notification for every field), so the
    // answer moves with HEAD and the operation; `open` is the page's and
    // stays apart.
    #[qslot]
    fn message_edit(
        &self,
        open: bool,
        tree: One<TreeStanding>,
        oid_hex: String,
        stash: bool,
    ) -> String {
        platitude_core::offers::message_edit(open, &tree, &oid_hex, stash)
            .as_str()
            .to_string()
    }

    /// The move a press on a ref adds up to (`offers::switch_action`):
    /// the word `RepoPage.switchToRef` branches on — `switch` /
    /// `materialize` / `move` / `holder`, or `""`, also for any row but a
    /// branch's or a remote branch's (the chip's own `kind`, which the
    /// sidebar's `refSwitchRequested` hands on too) and for no local branch
    /// to land on (`offers::SwitchTarget`) — and the checkout a `switch` or
    /// a `materialize` sends (`SwitchAction::checkout`): a remote row's
    /// local branch made at the commit the row showed (`lead.at`). `lead`
    /// is the row as `refMenu` takes it, `local_listed` whether its local
    /// branch is there.
    #[qslot]
    fn switch_move(
        &self,
        lead: One<RowLead>,
        tree: One<TreeStanding>,
        local_listed: bool,
    ) -> One<crate::encode::SwitchMove> {
        let action = platitude_core::offers::switch_action(
            platitude_core::offers::SwitchTarget::from_words(&lead.kind, &lead.local),
            &tree,
            lead.leads == platitude_core::offers::Leads::Holder,
            local_listed,
        );
        One::new(crate::encode::SwitchMove {
            action: action.as_str().to_string(),
            checkout: action.checkout(&lead.full, &lead.local, crate::encode::oid_arg(&lead.at)),
        })
    }

    /// The local branch `local` moved to `start` before HEAD lands on it —
    /// what the question a move that loses commits answers to. Always one,
    /// through `Optional` all the same, since `One` asks its record for a
    /// default and a checkout has none.
    #[qslot]
    fn move_onto(
        &self,
        local: String,
        start: String,
    ) -> Optional<platitude_core::branch::CheckoutTarget> {
        Optional::some(platitude_core::branch::CheckoutTarget::ForceCreate { local, start })
    }

    /// Whether the move a press already sent has reached the screen —
    /// `RepoPage` holds the next press until it has, so a double press
    /// sends one command. `landing_listed`: the branch it lands on is
    /// listed.
    #[qslot]
    fn move_landed(&self, landing: String, tree: One<TreeStanding>, landing_listed: bool) -> bool {
        platitude_core::offers::move_landed(&landing, &tree, landing_listed)
    }

    /// Whether `name` is the branch HEAD is on — the name a question draws
    /// in the current branch's colour (デザイン規約 §ref の種別). The two
    /// sides of a conflict ask the model instead
    /// (`WorktreeModel.sideOursCurrent`), a chip its own record (`isHead`).
    #[qslot]
    fn is_current(&self, tree: One<TreeStanding>, name: String) -> bool {
        tree.is_current(&name)
    }

    /// The folder name a clone of `url` would land in, offered before
    /// anybody types one; `""` where the URL carries none, which leaves the
    /// accept button refusing.
    #[qslot]
    fn clone_folder_name(&self, url: String) -> String {
        platitude_core::remote::folder_name_for(&url)
    }

    /// The repository's page on GitHub for a remote URL that names one,
    /// `""` for any other (`web_link::github_repo`) — what decides whether a
    /// remote's links are offered at all.
    #[qslot]
    fn github_repo(&self, url: String) -> String {
        platitude_core::web_link::github_repo(&url).unwrap_or_default()
    }

    /// A commit's page in that repository; `""` for an id that is none.
    #[qslot]
    fn github_commit_link(&self, repo: String, oid: String) -> String {
        crate::encode::oid_arg(&oid)
            .map(|oid| platitude_core::web_link::commit(&repo, &oid))
            .unwrap_or_default()
    }

    /// A branch's page, by the name it has on that remote.
    #[qslot]
    fn github_branch_link(&self, repo: String, name: String) -> String {
        platitude_core::web_link::branch(&repo, &name)
    }

    #[qslot]
    fn github_tag_link(&self, repo: String, name: String) -> String {
        platitude_core::web_link::tag(&repo, &name)
    }

    /// The comparison `git diff <from> <to>` makes; `""` unless both are
    /// ids.
    #[qslot]
    fn github_compare_link(&self, repo: String, from: String, to: String) -> String {
        match (crate::encode::oid_arg(&from), crate::encode::oid_arg(&to)) {
            (Some(from), Some(to)) => platitude_core::web_link::compare(&repo, &from, &to),
            _ => String::new(),
        }
    }

    /// `path` as it stands in commit `oid`; `""` for an id that is none.
    #[qslot]
    fn github_file_link(&self, repo: String, oid: String, path: String) -> String {
        crate::encode::oid_arg(&oid)
            .map(|oid| platitude_core::web_link::file(&repo, &oid, &path))
            .unwrap_or_default()
    }

    /// Lines `first..=last` of `path` in commit `oid` (`file_lines`); `""`
    /// for an id that is none or a line that is not one.
    #[qslot]
    fn github_lines_link(
        &self,
        repo: String,
        oid: String,
        path: String,
        first: i32,
        last: i32,
    ) -> String {
        let (Some(oid), Some(lines)) = (crate::encode::oid_arg(&oid), file_lines(first, last))
        else {
            return String::new();
        };
        platitude_core::web_link::lines(&repo, &oid, &path, lines)
    }

    /// Which of the remotes holding something a menu leads with — the
    /// preferred one where it holds it, else the first by name
    /// (`web_link::lead`); `""` where none does.
    #[qslot]
    fn link_lead(&self, preferred: String, holders: Vec<String>) -> String {
        platitude_core::web_link::lead(&preferred, &holders)
            .unwrap_or_default()
            .to_string()
    }

    /// Where a link to one side of the diff the commit card shows points
    /// (`web_link::side_at`): commit `sha` against `parent`, or —
    /// `comparing` — `from` against `to`. `undefined` where that side has
    /// no commit (a root commit's before) or an id is none.
    #[qslot]
    fn github_side_at(
        &self,
        newer: bool,
        comparing: bool,
        sha: String,
        parent: String,
        from: String,
        to: String,
    ) -> Optional<LinkAt> {
        use platitude_core::web_link::{DiffOf, side_at};
        let id = crate::encode::oid_arg;
        let diff = if comparing {
            id(&from)
                .zip(id(&to))
                .map(|(from, to)| DiffOf::Pair { from, to })
        } else {
            id(&sha).map(|commit| DiffOf::Commit {
                commit,
                parent: id(&parent),
            })
        };
        Optional::new(
            diff.and_then(|diff| side_at(diff, newer))
                .map(|side| LinkAt {
                    held: side.held.to_hex(),
                    at: side.at.to_hex(),
                }),
        )
    }

    /// The folder a path sits in, as a `file:` URL for a chooser to start
    /// in; empty where there is no folder above it. The reverse of
    /// [`Self::picked_path`]: separators, Windows' drive letters and
    /// percent-encoding are not QML's to spell.
    #[qslot]
    fn folder_url_of(&self, path: String) -> String {
        let path = path.trim();
        if path.is_empty() {
            return String::new();
        }
        std::path::Path::new(path)
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .map(crate::urlpath::file_url)
            .unwrap_or_default()
    }

    /// What a row of the `Copy path/reference` card puts on the clipboard
    /// for `paths` under the worktree at `root`, in the form its word
    /// names (`urlpath::PathForm`); empty for a word that names none. A
    /// `first` line of 0 names no line.
    #[qslot]
    fn path_copy(
        &self,
        form: String,
        root: String,
        paths: Vec<String>,
        first: i32,
        last: i32,
    ) -> String {
        let lines = (first > 0).then_some((first, last.max(first)));
        crate::urlpath::PathForm::from_word(&form).map_or_else(String::new, |form| {
            crate::urlpath::path_copy(form, &root, &paths, lines)
        })
    }

    /// Whether two spellings name one folder: git's worktree paths and a
    /// session's differ in separator on Windows and in case on Windows and
    /// macOS. Two empty paths are not the same folder.
    #[qslot]
    fn same_path(&self, one: String, other: String) -> bool {
        !one.is_empty()
            && platitude_core::session::same_path_key(&one)
                == platitude_core::session::same_path_key(&other)
    }

    /// The local path a `file://` URL names — what a box shows once the
    /// platform's chooser answers, for a folder or a file alike.
    #[qslot]
    fn picked_path(&self, url: String) -> String {
        crate::urlpath::file_url_to_path(&url)
            .to_string_lossy()
            .into_owned()
    }

    /// A typed identity in its halves (`trailers::split_identity`): the
    /// address empty where nothing in the text reads as one, the name
    /// where nothing stands before an address.
    #[qslot]
    fn identity_of(&self, text: String) -> One<crate::encode::Identity> {
        One::new(crate::encode::Identity::typed(&text))
    }

    /// Whether renaming tag `from` to `to` changes only the letters' case,
    /// which core refuses (`tag::changes_case_only`) — asked by the name
    /// boxes, so the box says it before the press.
    #[qslot]
    fn tag_rename_case_only(&self, from: String, to: String) -> bool {
        platitude_core::tag::changes_case_only(&from, &to)
    }

    /// The pair two boxes hold, as a write hands it to git and git reports
    /// it back (`identity::IdentityValues`: each half trimmed) — what the
    /// form compares with git's and saves (`IdentityFields.given`).
    #[qslot]
    fn identity_given(&self, name: String, email: String) -> One<crate::encode::Identity> {
        let given = platitude_core::identity::IdentityValues::new(&name, &email);
        One::new(crate::encode::Identity {
            name: given.name().to_string(),
            email: given.email().to_string(),
        })
    }

    /// Whether git takes no commit by the name a box holds
    /// (`identity::IdentityValues::name_refused`): empty, or nothing but
    /// the characters git drops — the form's Save stays greyed for it
    /// (`IdentityFields.nameRefused`).
    #[qslot]
    fn identity_name_refused(&self, name: String) -> bool {
        platitude_core::identity::IdentityValues::new(&name, "").name_refused()
    }

    /// Which of a commit's two people the commit box's `git commit` has git
    /// record (`identity::Needs::of_commit`, its word): an amend keeping
    /// HEAD's author, and a commit ending the cherry-pick standing here
    /// (`op_command`, `WorktreeModel.opCommand`), take the committer alone.
    #[qslot]
    fn commit_needs(&self, amend: bool, reset_author: bool, op_command: String) -> String {
        let picking = op_command == platitude_core::integrate::InProgress::CherryPick.command();
        platitude_core::identity::Needs::of_commit(amend, reset_author, picking)
            .word()
            .to_string()
    }

    /// Which of a commit's two people the exit card's `--continue` has git
    /// record where it makes the stopped step's commit
    /// (`identity::Needs::of_continue`, its word): a rebase's and a
    /// cherry-pick's keep the stopped commit's author and take the committer
    /// alone. `op_command` is `WorktreeModel.opCommand`.
    #[qslot]
    fn continue_needs(&self, op_command: String) -> String {
        use platitude_core::identity::Needs;
        platitude_core::integrate::InProgress::named(&op_command)
            .map_or(Needs::Both, Needs::of_continue)
            .word()
            .to_string()
    }

    /// The identity as a box shows it and `identityOf` reads it back
    /// (`trailers::spell_identity`: `Name <address>`).
    #[qslot]
    fn identity_text(&self, name: String, email: String) -> String {
        platitude_core::trailers::spell_identity(&name, &email)
    }

    /// The key a file row is chosen, walked and opened by in the pane
    /// (`encode::file_key`: `<bucket>:<path>`).
    #[qslot]
    fn file_key(&self, bucket: String, path: String) -> String {
        crate::encode::file_key(&bucket, &path)
    }

    /// That key taken apart (`encode::file_of_key`); `undefined` for a key
    /// no colon divides — apart from a commit's file, whose bucket is empty.
    #[qslot]
    fn file_of_key(&self, key: String) -> Optional<crate::encode::KeyedFile> {
        Optional::new(crate::encode::file_of_key(&key).map(|(bucket, path)| {
            crate::encode::KeyedFile {
                bucket: bucket.to_string(),
                path: path.to_string(),
            }
        }))
    }

    /// The last segment of a path, cut where the platform ends a folder.
    #[qslot]
    fn path_leaf(&self, path: String) -> String {
        crate::urlpath::path_leaf(&path).to_string()
    }

    /// Whoever a message being typed credits, in the records a commit's
    /// own trailers reach the details pane as. Which lines count is
    /// `platitude_core::trailers`' alone.
    #[qslot]
    fn co_authors_of(&self, body: String) -> Mates {
        crate::encode::mates_of(&platitude_core::trailers::co_authors_in(&body))
    }

    /// Whether git takes a typed name in its composed form (NFC) — git on
    /// the Mac, which undoes the decomposition the Mac's disks do
    /// (`core.precomposeUnicode`, which `git init` sets there), on what it
    /// is handed too. A name decomposed the other way (pasted out of a
    /// Finder name) is then the one composed: the boxes compare that with
    /// the names there, which git lists composed. The disks keep the two
    /// forms as one name besides.
    #[qslot]
    fn names_composed(&self) -> bool {
        platitude_core::ref_files::System::HERE == platitude_core::ref_files::System::Mac
    }

    /// The remote among `taken` whose name differs from `name` only in
    /// letter case, "" for none: on a case-insensitive disk the two keep
    /// their tracking branches in one folder (`refs/remotes/Origin/` is
    /// `origin`'s), so the fetches of both land on the same branches
    /// (measured on Windows). Refused on every disk, as a branch's box
    /// refuses a name its neighbour differs from only in case.
    #[qslot]
    fn case_twin(&self, name: String, taken: Vec<String>) -> String {
        let lower = name.to_lowercase();
        taken
            .into_iter()
            .find(|other| *other != name && other.to_lowercase() == lower)
            .unwrap_or_default()
    }

    /// The same for a stash's label: free text on one line.
    #[qslot]
    fn valid_stash_message(&self, message: String) -> bool {
        platitude_core::stash::is_valid_message(&message)
    }

    /// What somebody called a stash, out of the line the list shows; empty
    /// where the whole line is git's own (`WIP on …`). Asked before a pop,
    /// the last moment the entry is there.
    #[qslot]
    fn stash_label(&self, message: String) -> String {
        platitude_core::stash::label_in(&message).to_string()
    }
}

/// What the row's commit is, what git can record and what the card's
/// worktree holds, as the graph and the tab answered them
/// (`GraphModel.parentCount` / `fastForwards` / `carriesWork`,
/// `RepoTab.authorMissing` / `committerMissing` / `mergeMakesCommit`).
struct RowAnswers {
    parents: Option<u32>,
    /// How many parents the commit's first parent has.
    parent_parents: Option<u32>,
    /// Where a shallow clone's history stops against the commit.
    shallow: menu::Shallow,
    fast_forward: Option<bool>,
    identity: platitude_core::identity::Recordable,
    merge_commits: bool,
    /// The WORKTREE card's worktree holds uncommitted work, as its last
    /// reading found it (`GraphModel.carriesWork`).
    worktree_changed: bool,
}

/// The row as the menu's type reads it (`menu::Subject`): the kind only
/// where the row names a ref of a kind a menu names itself by — a row that
/// names none is a commit's —, the WORKTREE card's worktree off the row's,
/// where a new one goes off the worktrees' answer, and what a drop or
/// `--hard` takes off the tree's reading.
#[expect(
    clippy::too_many_arguments,
    reason = "the slot's records, handed on as `GitFacts.menuOn` took them"
)]
fn subject<'a>(
    seen: menu::Seen,
    lead: &'a RowLead,
    commit: Option<platitude_core::Oid>,
    history: Option<menu::History>,
    open: bool,
    reading: &'a crate::encode::TreeReading,
    far: FarSide,
    local_listed: bool,
    push: Option<&'a PushRecord>,
    card: Option<&'a CardRecord>,
    reader: Option<menu::Reader<'a>>,
    shape: RowAnswers,
) -> menu::Subject<'a> {
    // The anchors of what the row reads through (`menu::reading`): the
    // branch it lands on, that branch's upstream as its card names it, and
    // where its push goes.
    let upstream = match card {
        Some(CardRecord::Branch(up)) if !up.upstream.is_empty() => Some(if up.upstream_here {
            menu::UpstreamName::Here(&up.upstream)
        } else {
            menu::UpstreamName::Remote(&up.upstream)
        }),
        _ => None,
    };
    menu::Subject {
        seen,
        kind: (!lead.full.is_empty())
            .then(|| platitude_core::offers::RefKind::from_word(&lead.kind))
            .flatten(),
        name: &lead.full,
        commit,
        history,
        open,
        tree: &reading.standing,
        leads: lead.leads,
        far,
        local_listed,
        owning: lead.owning,
        worktree: lead.card.as_ref().map(|card| menu::RowWorktree {
            main: card.change == crate::models::nav::MAIN,
            here: lead.card_here,
            locked: card.change == crate::models::nav::LOCKED,
            changed: shape.worktree_changed,
        }),
        placing: lead.placing,
        push: push
            .and_then(|push| PushStanding::from_word(&push.state))
            .unwrap_or_default(),
        local: &lead.local,
        reader,
        upstream,
        push_to: push.map_or("", |push| push.target.as_str()),
        tip_held_elsewhere: reading.head_reached_elsewhere,
        uncommitted: reading.hard_reset_takes > 0,
        lfs_stuck: reading.hard_reset_not_copied,
        parents: shape.parents,
        parent_parents: shape.parent_parents,
        shallow: shape.shallow,
        fast_forward: shape.fast_forward,
        identity: shape.identity,
        merge_commits: shape.merge_commits,
        conflicts: reading.conflict_count > 0,
    }
}

/// The lines of a file QML names by its first and last line numbers,
/// numbered from 1; `None` where `first` is no line or `last` is negative.
/// A `last` before `first` — `0` among them — is `first`.
fn file_lines(first: i32, last: i32) -> Option<RangeInclusive<u32>> {
    let first = u32::try_from(first).ok().filter(|&first| first > 0)?;
    let last = u32::try_from(last).ok()?;
    Some(first..=last.max(first))
}

/// Where a link to one side of a diff points (`GitFacts.githubSideAt`):
/// the commit whose file it is (`at`) and the commit a remote has to have
/// for the page to be there (`held`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LinkAt {
    pub held: String,
    pub at: String,
}

impl Record for LinkAt {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("held", &self.held)
            .put("at", &self.at)
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            held: field(map, "held")?,
            at: field(map, "at")?,
        })
    }
}

/// The rule a name box turns `name` down by (`ref_name::refusal`), as a
/// word `Words.nameFault` says (`RepoTab::name_fault`). `kind` is the ref
/// the box names — `branch`, `tag`, `remote`, or `tracking` for a remote
/// branch's rename on `remote`.
pub(crate) fn name_fault(
    kind: &str,
    name: &str,
    remote: &str,
    store: platitude_core::repo::RefStore,
    path_limit: Option<platitude_core::ref_files::PathLimit>,
) -> String {
    use platitude_core::ref_files::Fault;
    use platitude_core::ref_name::{RefKind, Refusal, refusal};
    use platitude_core::tag::NameFault;
    let kind = match kind {
        "tag" => RefKind::Tag,
        "remote" => RefKind::Remote,
        "tracking" => RefKind::Tracking { remote },
        _ => RefKind::Branch,
    };
    // A piece to take out, or the start or end the name may not have — one
    // sentence each (`Words.nameFault`); the system's pieces and ends said
    // as git's are; a name too long by the limit of one part, its own where
    // it has no `/`, and the unit the disk counts in.
    match refusal(kind, name, store, path_limit) {
        None => String::new(),
        Some(Refusal::Format(fault)) => match fault {
            NameFault::Empty => "empty".into(),
            NameFault::Control => "control".into(),
            NameFault::Space => "space".into(),
            NameFault::Char(c) => format!("piece:{c}"),
            NameFault::DotDot => "piece:..".into(),
            NameFault::AtBrace => "piece:@{".into(),
            NameFault::DoubleSlash => "piece://".into(),
            NameFault::DotStart { first: false } => "piece:/.".into(),
            NameFault::LockEnd { last: false } => "piece:.lock/".into(),
            NameFault::SlashStart => "starts:/".into(),
            NameFault::DotStart { first: true } => "starts:.".into(),
            NameFault::SlashEnd => "ends:/".into(),
            NameFault::LockEnd { last: true } => "ends:.lock".into(),
            NameFault::DotEnd => "ends:.".into(),
        },
        Some(Refusal::LeadingDash) => "starts:-".into(),
        Some(Refusal::Head) => "head".into(),
        Some(Refusal::Path) => "path".into(),
        Some(Refusal::System(fault)) => match fault {
            Fault::Char(c) => format!("piece:{c}"),
            Fault::DotEnd { last: false } => "piece:./".into(),
            Fault::DotEnd { last: true } => "ends:.".into(),
            Fault::Reserved(part) => format!("reserved:{part}"),
            Fault::Long { most, bytes } => {
                let part = if name.contains('/') { "-part" } else { "" };
                let unit = if bytes { "-bytes" } else { "" };
                format!("long{part}{unit}:{most}")
            }
        },
    }
}

qml_register!(GitFacts, "GitFacts", singleton = true);

#[cfg(test)]
mod tests;
