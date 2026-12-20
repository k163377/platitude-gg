//! What the walk knew about each drawn row that no delegate draws: the
//! marks it left, the parenthood the lanes only picture, the index a commit
//! is found by, and which row a key names (`key.rs`).
//!
//! Beside the rows: `GraphRowItem` is at the fifteen fields
//! `#[derive(QModelItem)]` allows, and none of this is a role — menus ask
//! for it as they open (`publishedAt` / `rebaseRewritesPublished` /
//! `branchDeleteMerged`), and a choice of commits for the lanes between
//! its rows (`chosenRows`). Kept in step with the rows at the four places
//! they move: cleared in `reset_unnotified`, extended in `take_chunk`,
//! rebuilt whole in `replace_walk` and `relay_walk`.

use platitude_core::menu::History;
use platitude_core::publish::WalkedRow;

use super::*;
use crate::encode::CommitStand;

/// One row's share: its commit's id — none on a row of uncommitted work —
/// whether a remote already has it, and where its parents end in
/// [`GraphModel::parent_oids`].
#[derive(Clone, Copy)]
pub(super) struct RowMark {
    oid: Option<Oid>,
    published: bool,
    /// One past this row's last parent; the row before says where they
    /// start (zero for the first). A span, not a list per row: two
    /// allocations for the whole window instead of one per row.
    parents_end: u32,
}

impl RowMark {
    pub(super) fn oid(&self) -> Option<Oid> {
        self.oid
    }
}

/// What one row comes in marked with: its commit's, or whose uncommitted
/// work it is.
pub(super) enum Incoming<'a> {
    Commit {
        oid: Oid,
        published: bool,
        parents: &'a [Oid],
    },
    Here,
    Other(&'a platitude_core::session::Carried),
}

impl<'a> Incoming<'a> {
    pub(super) fn of(row: &'a LogRow) -> Self {
        match &row.node {
            RowNode::Commit(commit) => Self::Commit {
                oid: commit.oid,
                published: commit.published,
                parents: &commit.parents,
            },
            RowNode::Worktree(Whose::Here) => Self::Here,
            RowNode::Worktree(Whose::Other(carried)) => Self::Other(carried),
        }
    }
}

impl GraphModel {
    pub(super) fn clear_marks(&mut self) {
        // The first rewrite of a drain keeps the rows as they stood, the
        // rest only clear (`prior`).
        if self.prior.is_none() {
            self.prior = Some(std::mem::take(&mut self.marks));
        } else {
            self.marks.clear();
        }
        self.parent_oids.clear();
        self.index.clear();
        self.carried.clear();
        self.carried_revision = self.carried_revision.wrapping_add(1);
    }

    /// Takes the marks off a chunk of walked rows, in the rows' order.
    pub(super) fn extend_marks(&mut self, rows: &[LogRow]) {
        self.marks.reserve(rows.len());
        self.index.reserve(rows.len());
        for row in rows {
            self.push_mark(Incoming::of(row));
        }
        // Once per chunk (a handful per walk). The stable sort: it finds
        // everything before this chunk already in order and merges the
        // chunk in.
        self.index.sort();
    }

    /// One row's marks, after the ones already kept — a walked row's, or a
    /// row a relaying keeps (`relay.rs`). The caller sorts the index.
    pub(super) fn push_mark(&mut self, incoming: Incoming<'_>) {
        // A tally is a count of files; one past `i32` is not a working
        // tree anybody has.
        let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        // Filed by the index the delegate asks with; a row with no entry is
        // not another worktree's (`carried_at` answers `undefined`).
        if let Incoming::Other(carried) = incoming {
            let k = &carried.kinds;
            self.carried.insert(
                self.marks.len(),
                super::CarriedRow {
                    name: carried.name.to_string(),
                    path: carried.path.clone(),
                    home: carried.main,
                    head: carried.head.to_hex(),
                    tally: Some(Tally {
                        added: count(k.added),
                        modified: count(k.modified),
                        deleted: count(k.deleted),
                        renamed: count(k.renamed),
                        copied: count(k.copied),
                        conflicted: count(k.conflicted),
                    }),
                },
            );
            self.carried_revision = self.carried_revision.wrapping_add(1);
        }
        let (oid, published) = match incoming {
            Incoming::Commit {
                oid,
                published,
                parents,
            } => {
                self.parent_oids.extend(parents.iter().copied());
                // Only a commit is found by its id: a row of uncommitted work
                // names no object, and is found by whose it is (`row_by_key`).
                self.index.push((oid, self.marks.len() as u32));
                (Some(oid), published)
            }
            Incoming::Here | Incoming::Other(_) => (None, false),
        };
        self.marks.push(RowMark {
            oid,
            published,
            parents_end: self.parent_oids.len() as u32,
        });
    }

    /// The whole window at once, for a pass that replaced it.
    pub(super) fn replace_marks(&mut self, rows: &[LogRow]) {
        self.clear_marks();
        self.extend_marks(rows);
    }

    pub(super) fn published_row(&self, row: usize) -> bool {
        self.marks.get(row).is_some_and(|mark| mark.published)
    }

    pub(super) fn parents_of(&self, row: usize) -> &[Oid] {
        let Some(mark) = self.marks.get(row) else {
            return &[];
        };
        let start = row
            .checked_sub(1)
            .and_then(|before| self.marks.get(before))
            .map_or(0, |before| before.parents_end as usize);
        self.parent_oids
            .get(start..mark.parents_end as usize)
            .unwrap_or_default()
    }

    /// What the commits read for the graph say of commit `oid` as a menu
    /// stands on it, beside HEAD's `head` — the parents off its own row,
    /// whole even where one lies past the window, and how HEAD's branch has
    /// it off the rows asked ([`Self::asked_rows`]). Whether it only moves
    /// that branch forward is another walk over those, made where `forward`
    /// asks for it.
    pub(super) fn stand_of(&self, oid: Oid, head: Option<Oid>, forward: bool) -> CommitStand {
        let counted = |row: Option<usize>| {
            row.map(|row| u32::try_from(self.parents_of(row).len()).unwrap_or(u32::MAX))
        };
        CommitStand {
            oid: Some(oid),
            parents: counted(self.row_at(&oid)),
            parent_parents: counted(self.first_parent_row(&oid)),
            shallow: self.shallow_of(&oid),
            history: head.and_then(|head| self.asked_history(oid, head)),
            fast_forward: head
                .filter(|_| forward)
                .and_then(|head| self.reaches_between(oid, head)),
        }
    }

    /// The drawn row of drawn commit `oid`'s first parent; `None` where
    /// either has no row.
    fn first_parent_row(&self, oid: &Oid) -> Option<usize> {
        let row = self.row_at(oid)?;
        let parent = self.parents_of(row).first()?;
        self.row_at(parent)
    }

    /// Where a shallow clone's history stops against commit `oid`: the
    /// commit is an edge, or the first parent of its drawn row is
    /// (`GraphModel::shallow`).
    fn shallow_of(&self, oid: &Oid) -> platitude_core::menu::Shallow {
        use platitude_core::menu::Shallow;
        let edge = |oid: &Oid| self.shallow.binary_search(oid).is_ok();
        if edge(oid) {
            return Shallow::Edge;
        }
        let parent = self
            .row_at(oid)
            .and_then(|row| self.parents_of(row).first());
        if parent.is_some_and(edge) {
            Shallow::OnEdge
        } else {
            Shallow::Whole
        }
    }

    /// Whether drawn row `child` names drawn row `parent` among its parents —
    /// the two ends of one of the graph's edges, with no node on it between.
    pub(super) fn is_parent_of(&self, parent: usize, child: usize) -> bool {
        self.marks
            .get(parent)
            .and_then(RowMark::oid)
            .is_some_and(|oid| self.parents_of(child).contains(&oid))
    }

    /// The lanes a list of drawn rows (walk order) draws between neighbours,
    /// as `(above, below)` per row (`ChosenRow::lane_above`): "" at the
    /// list's two ends, "solid" from a row down to its parent, as the graph
    /// draws that edge, and "dashed" otherwise — commits between the two,
    /// a row from another line, or a stash's leash to its base, which the
    /// graph dashes too.
    pub(super) fn chosen_lanes(&self, rows: &[usize]) -> Vec<(&'static str, &'static str)> {
        let links: Vec<&'static str> = rows
            .windows(2)
            .map(|pair| {
                let stash = self
                    .rows
                    .get(pair[0])
                    .is_some_and(|row| !row.stash_ref.is_empty());
                if self.is_parent_of(pair[1], pair[0]) && !stash {
                    "solid"
                } else {
                    "dashed"
                }
            })
            .collect();
        (0..rows.len())
            .map(|k| {
                let above = k.checked_sub(1).and_then(|up| links.get(up)).copied();
                (above.unwrap_or(""), links.get(k).copied().unwrap_or(""))
            })
            .collect()
    }

    /// The commits the range questions read, in walk order: the ones only a
    /// hidden branch reaches (`session::Undrawn`), and then the drawn ones —
    /// so a hidden branch answers as a drawn one does.
    pub(super) fn asked_rows(&self) -> impl Iterator<Item = WalkedRow<'_>> {
        let drawn = self.marks.iter().enumerate().filter_map(|(row, mark)| {
            Some(WalkedRow {
                oid: mark.oid?,
                parents: self.parents_of(row),
                published: mark.published,
            })
        });
        self.undrawn.rows().chain(drawn)
    }

    /// Whether `oid` is one of them.
    fn asks_of(&self, oid: &Oid) -> bool {
        self.row_at(oid).is_some() || self.undrawn.row_of(oid).is_some()
    }

    /// Whether a remote already has `oid`; false for a commit that is none
    /// of them.
    pub(super) fn published(&self, oid: &Oid) -> bool {
        match self.row_at(oid) {
            Some(row) => self.published_row(row),
            None => self.undrawn.row_of(oid).is_some_and(|row| row.published),
        }
    }

    /// The key of the row at `row`; `None` past the rows.
    pub(super) fn key_of(&self, row: usize) -> Option<RowKey> {
        let mark = self.marks.get(row)?;
        Some(match (mark.oid, self.carried.get(&row)) {
            (Some(oid), _) => RowKey::Commit(oid),
            (None, Some(carried)) => RowKey::Other(carried.path.clone()),
            (None, None) => RowKey::Here,
        })
    }

    /// Where the commit at `row` before this drain rewrote the rows stands
    /// now (`prior`) — the row itself where it rewrote none; `None` for a
    /// row that was no commit or past the rows then, or a commit drawn no
    /// more.
    pub(super) fn commit_row_now(&self, row: usize) -> Option<usize> {
        let before = self.prior.as_ref().unwrap_or(&self.marks);
        self.row_at(&before.get(row)?.oid?)
    }

    /// Which row a key names now; `None` when this pass draws none.
    pub(super) fn row_by_key(&self, key: &RowKey) -> Option<usize> {
        match key {
            RowKey::Commit(oid) => self.row_at(oid),
            // Only ever the top row, where the walk lays it
            // (`session::walk`); a pass whose top is another worktree's row
            // has none.
            RowKey::Here => self
                .marks
                .first()
                .filter(|mark| mark.oid.is_none() && !self.carried.contains_key(&0))
                .map(|_| 0),
            RowKey::Other(path) => self
                .carried
                .iter()
                .find(|(_, carried)| carried.path == *path)
                .map(|(row, _)| *row),
        }
    }

    /// Which row an id is drawn on; `None` when none is.
    pub(super) fn row_at(&self, oid: &Oid) -> Option<usize> {
        self.index
            .binary_search_by(|(drawn, _)| drawn.cmp(oid))
            .ok()
            .and_then(|at| self.index.get(at))
            .map(|(_, row)| *row as usize)
    }

    /// The same for an id given as hex; `None` for a string that is no id.
    pub(super) fn row_of_hex(&self, oid_hex: &str) -> Option<usize> {
        let oid = crate::encode::oid_arg(oid_hex)?;
        self.row_at(&oid)
    }

    /// Whether `from` reaches `to` off the rows asked ([`Self::asked_rows`]),
    /// or `None` where the window cannot say. Both ends must be among them,
    /// checked first, so an end older than the window (git's to answer then)
    /// costs no walk.
    pub(super) fn reaches_between(&self, from: Oid, to: Oid) -> Option<bool> {
        if from != to && !(self.asks_of(&from) && self.asks_of(&to)) {
            return None;
        }
        platitude_core::publish::reaches(self.asked_rows(), from, to)
    }

    /// How the branch HEAD is on has `oid` — whether HEAD's commit `head`
    /// reaches it, and down a straight line of first parents or past a
    /// merge —, off the rows asked; `None` where they cannot say. Reached,
    /// the line is always told (`publish::straight_down`); a line the window
    /// cut would read as past a merge, which greys no rebase.
    fn asked_history(&self, oid: Oid, head: Oid) -> Option<History> {
        if !self.reaches_between(head, oid)? {
            return Some(History::Off);
        }
        let straight =
            platitude_core::publish::straight_down(self.asked_rows(), head, oid).unwrap_or(false);
        Some(if straight {
            History::Straight
        } else {
            History::PastMerge
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn oid(n: u8) -> Oid {
        Oid::from_hex_str(&format!("{n:02x}").repeat(20)).unwrap()
    }

    fn commit(oid: Oid, parents: &[Oid]) -> Incoming<'_> {
        Incoming::Commit {
            oid,
            published: false,
            parents,
        }
    }

    /// What a reread is weighed by (`commit_row_now`): a commit row before the
    /// drain's first rewrite, by where its commit stands now; a row of
    /// uncommitted work not at all — it moves with its worktree.
    #[test]
    fn a_row_before_the_rewrite_is_found_by_its_commit_alone() {
        let mut model = GraphModel::default();
        model.push_mark(Incoming::Here);
        model.push_mark(commit(oid(3), &[oid(2)]));
        model.push_mark(commit(oid(2), &[]));
        model.index.sort();
        // A drain writes 5 and 4 in above 3, in two rewrites.
        model.clear_marks();
        model.push_mark(commit(oid(4), &[oid(3)]));
        model.push_mark(commit(oid(3), &[oid(2)]));
        model.push_mark(commit(oid(2), &[]));
        model.index.sort();
        model.clear_marks();
        model.push_mark(commit(oid(5), &[oid(4)]));
        model.push_mark(commit(oid(4), &[oid(3)]));
        model.push_mark(commit(oid(3), &[oid(2)]));
        model.push_mark(commit(oid(2), &[]));
        model.index.sort();

        assert_eq!(
            model.commit_row_now(0),
            None,
            "this window's row is no commit"
        );
        assert_eq!(
            model.commit_row_now(1),
            Some(2),
            "3, weighed off the rows before the first rewrite"
        );
        assert_eq!(model.commit_row_now(3), None, "past the rows then");
        // The next drain lets them go: the rows as they stand.
        model.prior = None;
        assert_eq!(model.commit_row_now(1), Some(1));
    }

    /// 3 ─ 2 ─ 1, with 4 forked off 1 and drawn between them.
    #[test]
    fn a_row_is_joined_to_the_parents_it_names_and_to_nothing_else() {
        let mut model = GraphModel::default();
        model.push_mark(commit(oid(3), &[oid(2)]));
        model.push_mark(commit(oid(4), &[oid(1)]));
        model.push_mark(commit(oid(2), &[oid(1)]));
        model.push_mark(commit(oid(1), &[]));

        assert!(model.is_parent_of(2, 0), "2 is 3's parent");
        assert!(model.is_parent_of(3, 2), "1 is 2's parent");
        assert!(!model.is_parent_of(2, 1), "4 does not come from 2");
        assert!(!model.is_parent_of(0, 2), "a child is no parent");
        assert!(
            !model.is_parent_of(9, 0),
            "a row past the window is nobody's parent"
        );
    }

    /// 5 on the merge 3 of 2 and 4: a squash of 5 folds into the merge, one
    /// of 3 into 2 — and a commit or a parent past the window has no count.
    #[test]
    fn a_commits_parents_and_its_first_parents_are_counted_off_the_rows() {
        let mut model = GraphModel::default();
        model.push_mark(commit(oid(5), &[oid(3)]));
        model.push_mark(commit(oid(3), &[oid(2), oid(4)]));
        model.push_mark(commit(oid(4), &[oid(1)]));
        model.push_mark(commit(oid(2), &[oid(1)]));
        model.index.sort();
        let own = |n: u8| model.stand_of(oid(n), None, false).parents;
        let first = |n: u8| model.stand_of(oid(n), None, false).parent_parents;

        assert_eq!((own(5), first(5)), (Some(1), Some(2)));
        assert_eq!((own(3), first(3)), (Some(2), Some(1)));
        assert_eq!((own(2), first(2)), (Some(1), None), "1 is not drawn");
        assert_eq!((own(9), first(9)), (None, None), "9 is not drawn");
    }

    /// 3 on 2 on 1, HEAD's branch at 2: the commit a menu stands on is read
    /// against it, and whether it only moves the branch forward where git
    /// lacks a person alone — nothing reads it with both there. No object
    /// name is a row with no commit, and with no HEAD to stand beside the
    /// window cannot say.
    #[test]
    fn a_menus_commit_is_read_beside_head_and_forward_only_for_a_missing_person() {
        use crate::encode::{CommitsHere, One};
        use platitude_core::identity::Recordable;
        let mut model = GraphModel::default();
        model.push_mark(commit(oid(3), &[oid(2)]));
        model.push_mark(commit(oid(2), &[oid(1)]));
        model.push_mark(commit(oid(1), &[]));
        model.index.sort();
        let stand = |name: String, head: String, author: bool| {
            let here = CommitsHere {
                people: Recordable {
                    author,
                    committer: true,
                },
                ..CommitsHere::default()
            };
            (*model.commit_stand(name, head, One::new(here))).clone()
        };
        let at = |n: u8, author| stand(oid(n).to_hex(), oid(2).to_hex(), author);
        let read = |stand: CommitStand| (stand.history, stand.fast_forward);

        assert_eq!(read(at(3, true)), (Some(History::Off), None));
        assert_eq!(read(at(3, false)), (Some(History::Off), Some(true)));
        assert_eq!(read(at(1, false)), (Some(History::Straight), Some(false)));
        assert_eq!(
            read(stand(oid(3).to_hex(), String::new(), false)),
            (None, None),
            "no HEAD to stand beside"
        );
        for name in ["", "not-an-object"] {
            assert_eq!(
                stand(name.into(), oid(2).to_hex(), false),
                CommitStand::default()
            );
        }
    }

    /// A clone cut under 2: 2 is the edge, 3 stands on it, 4 two above —
    /// and a history nothing was cut from stops nowhere.
    #[test]
    fn a_commit_is_read_against_where_the_clones_history_stops() {
        use platitude_core::menu::Shallow;
        let mut model = GraphModel::default();
        model.push_mark(commit(oid(4), &[oid(3)]));
        model.push_mark(commit(oid(3), &[oid(2)]));
        model.push_mark(commit(oid(2), &[]));
        model.index.sort();
        assert_eq!(model.shallow_of(&oid(2)), Shallow::Whole);

        model.shallow = Arc::new(vec![oid(2)]);
        assert_eq!(model.shallow_of(&oid(2)), Shallow::Edge);
        assert_eq!(model.shallow_of(&oid(3)), Shallow::OnEdge);
        assert_eq!(model.shallow_of(&oid(4)), Shallow::Whole);
        assert_eq!(model.shallow_of(&oid(9)), Shallow::Whole, "not drawn");
    }

    /// The same four rows, HEAD at 3: 2 and 1 are in its history down a
    /// straight line, 4 — forked off 1 — is not, and a commit the rows do
    /// not hold is git's to answer at the press. What greys a graph row's
    /// rewrites, and a merge or a rebase of a commit the branch has.
    #[test]
    fn a_commit_is_in_heads_history_where_heads_commit_reaches_it() {
        let mut model = GraphModel::default();
        model.push_mark(commit(oid(3), &[oid(2)]));
        model.push_mark(commit(oid(4), &[oid(1)]));
        model.push_mark(commit(oid(2), &[oid(1)]));
        model.push_mark(commit(oid(1), &[]));
        model.index.sort();

        let straight = Some(History::Straight);
        assert_eq!(model.asked_history(oid(2), oid(3)), straight);
        assert_eq!(model.asked_history(oid(1), oid(3)), straight);
        assert_eq!(model.asked_history(oid(3), oid(3)), straight, "HEAD's own");
        let off = Some(History::Off);
        assert_eq!(model.asked_history(oid(4), oid(3)), off, "4 forked off 1");
        assert_eq!(model.asked_history(oid(3), oid(4)), off, "nor is 3 in 4's");
        assert_eq!(model.asked_history(oid(9), oid(3)), None, "on no row");
    }

    /// 4 on a hidden branch forked off 2, which no row draws: it answers off
    /// the rows all the same, not as a commit past the window.
    #[test]
    fn a_hidden_branchs_commit_is_asked_about_as_a_drawn_one() {
        let mut model = GraphModel::default();
        model.push_mark(commit(oid(3), &[oid(2)]));
        model.push_mark(commit(oid(2), &[oid(1)]));
        model.push_mark(commit(oid(1), &[]));
        model.index.sort();
        assert_eq!(model.reaches_between(oid(4), oid(2)), None);

        let mut undrawn = Undrawn::default();
        undrawn.push(&WalkedRow {
            oid: oid(4),
            parents: &[oid(2)],
            published: true,
        });
        model.undrawn = Arc::new(undrawn);
        assert_eq!(model.reaches_between(oid(4), oid(2)), Some(true));
        assert_eq!(model.reaches_between(oid(3), oid(4)), Some(false));
        assert_eq!(model.asked_history(oid(4), oid(3)), Some(History::Off));
        assert!(model.published(&oid(4)) && !model.published(&oid(3)));
    }

    /// HEAD at 6 on a merge 5 of 3 and 4: the merge is down a straight
    /// line, and everything under it past one — the rebase there lays the
    /// branch again.
    #[test]
    fn a_commit_under_a_merge_is_in_heads_history_past_it() {
        let mut model = GraphModel::default();
        model.push_mark(commit(oid(6), &[oid(5)]));
        model.push_mark(commit(oid(5), &[oid(3), oid(4)]));
        model.push_mark(commit(oid(4), &[oid(1)]));
        model.push_mark(commit(oid(3), &[oid(1)]));
        model.push_mark(commit(oid(1), &[]));
        model.index.sort();

        assert_eq!(model.asked_history(oid(5), oid(6)), Some(History::Straight));
        let past = Some(History::PastMerge);
        assert_eq!(model.asked_history(oid(3), oid(6)), past, "its first side");
        assert_eq!(model.asked_history(oid(4), oid(6)), past, "its other side");
        assert_eq!(model.asked_history(oid(1), oid(6)), past);
    }

    /// The same four rows, listed as a choice would list them.
    #[test]
    fn a_choice_draws_solid_lanes_to_parents_and_dashed_ones_elsewhere() {
        let mut model = GraphModel::default();
        model.push_mark(commit(oid(3), &[oid(2)]));
        model.push_mark(commit(oid(4), &[oid(1)]));
        model.push_mark(commit(oid(2), &[oid(1)]));
        model.push_mark(commit(oid(1), &[]));

        assert_eq!(
            model.chosen_lanes(&[0, 2, 3]),
            [("", "solid"), ("solid", "solid"), ("solid", "")],
            "a straight run is solid all the way down"
        );
        assert_eq!(
            model.chosen_lanes(&[0, 1, 3]),
            [("", "dashed"), ("dashed", "solid"), ("solid", "")],
            "a row from another line is dashed to from above"
        );
        assert_eq!(
            model.chosen_lanes(&[0, 3]),
            [("", "dashed"), ("dashed", "")],
            "a commit between two chosen ones dashes the lane"
        );
        assert_eq!(model.chosen_lanes(&[2]), [("", "")], "one row has no lane");
    }

    /// A stash's leash to its base is dashed in the graph, so it is here.
    #[test]
    fn a_stash_is_dashed_to_its_base() {
        let mut model = GraphModel::default();
        model.push_mark(commit(oid(5), &[oid(1)]));
        model.push_mark(commit(oid(1), &[]));
        model.rows = vec![
            GraphRowItem {
                stash_ref: oid(5).to_hex(),
                ..GraphRowItem::default()
            },
            GraphRowItem::default(),
        ];

        assert!(
            model.is_parent_of(1, 0),
            "the walk keeps the base as the stash's parent"
        );
        assert_eq!(
            model.chosen_lanes(&[0, 1]),
            [("", "dashed"), ("dashed", "")]
        );
    }
}
