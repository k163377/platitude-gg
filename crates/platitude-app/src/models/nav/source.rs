use super::*;

/// Where a section's rows come from: what arrived, in the shape it
/// arrived in, answered row by row as the view asks. Built rows would be
/// a second copy of the snapshot on the Rust heap
/// (ci/baseline/code-costs-windows-x64.md §メモリの形).
#[derive(Default)]
pub(super) enum Source {
    #[default]
    Waiting,
    Locals(Arc<platitude_core::session::RefsSnapshot>),
    Remotes(Arc<platitude_core::session::RefsSnapshot>),
    Tags(Arc<platitude_core::session::RefsSnapshot>),
    Stashes(Vec<platitude_core::stash::StashEntry>),
    /// The worktrees, and which one this window shows (no entry says).
    Worktrees {
        list: Vec<platitude_core::worktrees::WorktreeEntry>,
        current: String,
    },
    /// The pending changes and the pane's order. A row is a bucket and an
    /// entry: an `MM` entry is one row under each side. The status is the
    /// one the session sent, shared with the other readers
    /// (`StatusMsg::status`) — or this list's own, where it is a picture
    /// with the stage presses in it or another worktree's.
    Files {
        status: Arc<platitude_core::status::WorktreeStatus>,
        order: Vec<FileAt>,
    },
}

impl platitude_core::mem::Footprint for Source {
    fn heap_bytes(&self) -> usize {
        match self {
            Self::Waiting => 0,
            // Counted under the session, which owns the snapshot.
            Self::Locals(_) | Self::Remotes(_) | Self::Tags(_) => 0,
            Self::Stashes(list) => list.heap_bytes(),
            Self::Worktrees { list, current } => list.heap_bytes() + current.heap_bytes(),
            Self::Files { status, order } => {
                crate::hub::own_status_bytes(status) + order.capacity() * size_of::<FileAt>()
            }
        }
    }
}

impl Source {
    pub(super) fn len(&self) -> usize {
        match self {
            Self::Waiting => 0,
            Self::Locals(snapshot) => snapshot.locals.len(),
            Self::Remotes(snapshot) => snapshot.remotes.len(),
            Self::Tags(snapshot) => snapshot.tags.len(),
            Self::Stashes(list) => list.len(),
            Self::Worktrees { list, .. } => list.len(),
            Self::Files { order, .. } => order.len(),
        }
    }

    pub(super) fn entry(&self, at: usize) -> Option<Entry<'_>> {
        match self {
            Self::Waiting => None,
            Self::Locals(snapshot) => snapshot.locals.get(at).map(Entry::Local),
            Self::Remotes(snapshot) => snapshot.remotes.get(at).map(Entry::Remote),
            Self::Tags(snapshot) => snapshot.tags.get(at).map(Entry::Tag),
            Self::Stashes(list) => list.get(at).map(Entry::Stash),
            Self::Worktrees { list, current } => {
                list.get(at).map(|entry| Entry::Worktree { entry, current })
            }
            Self::Files { status, order } => order.get(at).and_then(|row| {
                status.items.get(row.at as usize).map(|item| Entry::File {
                    item,
                    bucket: row.bucket,
                })
            }),
        }
    }

    /// Whose each remote row is, as the refs read found the remotes
    /// (`remote::Owners`); none for the sections no refs read fills.
    pub(super) fn owners(&self) -> Option<&platitude_core::remote::Owners> {
        match self {
            Self::Locals(snapshot) | Self::Remotes(snapshot) | Self::Tags(snapshot) => {
                Some(&snapshot.owners)
            }
            _ => None,
        }
    }

    /// The branch row named `short`, by binary search over the
    /// name-ordered section (`RefsSnapshot::local_named`).
    pub(super) fn branch_named(&self, short: &str) -> Option<&platitude_core::session::BranchItem> {
        match self {
            Self::Locals(snapshot) => snapshot.local_named(short),
            Self::Remotes(snapshot) => snapshot.remote_named(short),
            _ => None,
        }
    }

    /// The local branch named `short`, off any refs section's snapshot.
    pub(super) fn local_named(&self, short: &str) -> Option<&platitude_core::session::BranchItem> {
        match self {
            Self::Locals(snapshot) | Self::Remotes(snapshot) | Self::Tags(snapshot) => {
                snapshot.local_named(short)
            }
            _ => None,
        }
    }

    /// The branches `remote` carries here, by the name half alone
    /// (`main`, `feature/x`), in name order — what the upstream question
    /// offers (`UpstreamForm.qml`).
    ///
    /// The rows under `remote`'s name that it owns, not every row the name
    /// opens: the `my/` run also holds remote `my/fork`'s `my/fork/main`
    /// ([`platitude_core::remote::Owners::of`]). A row it fetches into
    /// another name is not looked for — that would walk every row.
    pub(super) fn branches_on(&self, remote: &str) -> Vec<&str> {
        self.remote_rows(remote).map(|(_, name)| name).collect()
    }

    /// The commits `remote`'s branches stand on, read the same way — what a
    /// menu asks which remotes have a commit with
    /// (`GraphModel.remotesHolding`).
    pub(super) fn tips_on(&self, remote: &str) -> Vec<platitude_core::Oid> {
        self.remote_rows(remote)
            .map(|(branch, _)| branch.oid)
            .collect()
    }

    /// Whether the listing has any reading under `remote`'s name that it
    /// fetches into, owned or beside another remote (`my`'s default writes
    /// `my/fork/main` as `my/fork`'s does) — the first one answers
    /// (`NavSectionModel::branchless_remotes`): the tree's folder of that
    /// name is then the remote's row.
    pub(super) fn has_rows_on(&self, remote: &str) -> bool {
        let Self::Remotes(snapshot) = self else {
            return false;
        };
        let prefix = format!("{remote}/");
        let from = snapshot
            .remotes
            .partition_point(|branch| branch.short.as_str() < prefix.as_str());
        snapshot.remotes[from..]
            .iter()
            .take_while(|branch| branch.short.starts_with(prefix.as_str()))
            .any(|branch| snapshot.owners.fetches_into(remote, &branch.short))
    }

    /// `remote`'s branches under its name with the name half of each — a
    /// remote named `a` owns none of `a/b`'s.
    fn remote_rows<'a>(
        &'a self,
        remote: &str,
    ) -> impl Iterator<Item = (&'a platitude_core::session::BranchItem, &'a str)> {
        let (rows, owners): (&'a [platitude_core::session::BranchItem], _) = match self {
            Self::Remotes(snapshot) => (&snapshot.remotes, Some(&snapshot.owners)),
            _ => (&[], None),
        };
        let prefix = format!("{remote}/");
        let from = rows.partition_point(|branch| branch.short.as_str() < prefix.as_str());
        let remote = remote.to_string();
        rows[from..]
            .iter()
            .map_while(move |branch| {
                let name = branch.short.as_str().strip_prefix(prefix.as_str())?;
                Some((branch, name))
            })
            .filter(move |(branch, _)| {
                owners
                    .and_then(|owners| owners.of(&branch.short))
                    .is_some_and(|owner| owner.remote == remote)
            })
    }

    /// Why git would not take `name` beside this section's branches or
    /// tags (`RefsSnapshot::local_clash` / `tag_clash`); `None` for every
    /// other section, and where nothing stands in the way.
    pub(super) fn name_clash(
        &self,
        name: &str,
        except: &str,
        case_folds: bool,
    ) -> Option<platitude_core::session::NameClash> {
        match self {
            Self::Locals(snapshot) => snapshot.local_clash(name, except, case_folds),
            Self::Tags(snapshot) => snapshot.tag_clash(name, except, case_folds),
            _ => None,
        }
    }

    /// Why `remote` would not take a branch called `name` beside the ones
    /// this section lists of it (`RefsSnapshot::remote_clash`); `None` for
    /// every other section, and where nothing stands in the way.
    pub(super) fn remote_clash(
        &self,
        remote: &str,
        name: &str,
        except: &str,
    ) -> Option<platitude_core::session::NameClash> {
        match self {
            Self::Remotes(snapshot) => snapshot.remote_clash(remote, name, except),
            _ => None,
        }
    }

    /// The tag row named `short`, through a separate name index — tags
    /// are not name-ordered (`RefsSnapshot::tag_named`).
    pub(super) fn tag_named(&self, short: &str) -> Option<&platitude_core::session::TagItem> {
        match self {
            Self::Tags(snapshot) => snapshot.tag_named(short),
            _ => None,
        }
    }

    /// Whether one of its rows goes by `name` (`Entry::known_as`): the refs
    /// asked through the snapshot's name indexes, as tens of thousands of
    /// them can stand, the short lists row by row.
    pub(super) fn lists(&self, name: &str) -> bool {
        match self {
            Self::Locals(_) | Self::Remotes(_) => self.branch_named(name).is_some(),
            Self::Tags(_) => self.tag_named(name).is_some(),
            _ => (0..self.len())
                .filter_map(|at| self.entry(at))
                .any(|of| of.known_as().as_str() == name),
        }
    }

    /// The remotes carrying tag `name`, once each, with whether it stands
    /// apart from the right reading (`RefsSnapshot::tag_remotes`).
    /// Empty before the remotes are read.
    pub(super) fn tag_carriers(&self, name: &str, against: &str) -> Vec<(&str, bool)> {
        match self {
            Self::Tags(snapshot) => snapshot.tag_remotes(name, against),
            _ => Vec::new(),
        }
    }

    /// Whether the reading of tag `name` on `commit` stands apart from the
    /// right one (`RefsSnapshot::tag_apart_at`).
    pub(super) fn tag_apart_at(
        &self,
        name: &str,
        commit: platitude_core::Oid,
        against: &str,
    ) -> bool {
        match self {
            Self::Tags(snapshot) => snapshot.tag_apart_at(name, commit, against),
            _ => false,
        }
    }

    /// Who the right reading of tag `name` belongs to, as a sentence lists
    /// them (`RefsSnapshot::tag_weighed_against`); empty where nobody.
    pub(super) fn tag_weighed_against(&self, name: &str, against: &str) -> String {
        match self {
            Self::Tags(snapshot) => snapshot.tag_weighed_against(name, against).join(", "),
            _ => String::new(),
        }
    }

    /// What a menu on tag `name` stands on (`RefsSnapshot::tag_menu`), off
    /// any refs section's snapshot; none before the refs are read.
    pub(super) fn tag_menu(&self, name: &str, against: &str, aim: &str) -> Option<TagMenu> {
        match self {
            Self::Locals(snapshot) | Self::Remotes(snapshot) | Self::Tags(snapshot) => {
                Some(snapshot.tag_menu(name, against, aim).into())
            }
            _ => None,
        }
    }

    /// What a menu's `push` row on local branch `name` stands on
    /// (`RefsSnapshot::branch_push`); `closed` in every other section.
    pub(super) fn branch_push(
        &self,
        name: &str,
        fallback: &str,
        open: bool,
        tree: &platitude_core::offers::TreeStanding,
    ) -> crate::encode::PushRecord {
        match self {
            Self::Locals(snapshot) => snapshot.branch_push(name, fallback, open, tree).into(),
            _ => platitude_core::remote::PushFacts::default().into(),
        }
    }

    /// What the toolbar's push stands on, read against any refs section's
    /// snapshot (`RefsSnapshot::head_push`) — and before the first one
    /// lands, against none: no remote yet to cut a name by or lease to.
    pub(super) fn head_push(
        &self,
        head: &platitude_core::remote::HeadPush,
        fallback: &str,
        open: bool,
    ) -> crate::encode::PushRecord {
        match self {
            Self::Locals(snapshot) | Self::Remotes(snapshot) | Self::Tags(snapshot) => {
                snapshot.head_push(head, fallback, open).into()
            }
            _ => platitude_core::session::RefsSnapshot::default()
                .head_push(head, fallback, open)
                .into(),
        }
    }

    /// What local branch `name`'s card reads of its upstream
    /// (`RefsSnapshot::branch_upstream`), off any refs section's snapshot;
    /// nothing over there before the refs are read.
    pub(super) fn branch_upstream(&self, name: &str) -> BranchUpstream {
        match self {
            Self::Locals(snapshot) | Self::Remotes(snapshot) | Self::Tags(snapshot) => {
                snapshot.branch_upstream(name).into()
            }
            _ => BranchUpstream::default(),
        }
    }

    /// The one remote a chip of tag `name` at `commit` draws the reading
    /// of (`RefsSnapshot::tag_aim_at`); empty where none.
    pub(super) fn tag_aim_at(&self, name: &str, commit: platitude_core::Oid) -> String {
        match self {
            Self::Tags(snapshot) => snapshot
                .tag_aim_at(name, commit)
                .unwrap_or_default()
                .to_string(),
            _ => String::new(),
        }
    }

    /// Where the remote carries the tag when that is not where this
    /// repository has it; empty when the two agree, when that remote does
    /// not carry the name, or before the remotes are read. Read off
    /// `tag_drifts`: no sidebar row is the remote's reading of a name that
    /// is here too.
    pub(super) fn tag_drift(&self, target: platitude_core::remote::RemoteTagRef<'_>) -> String {
        let Self::Tags(snapshot) = self else {
            return String::new();
        };
        snapshot
            .tag_drifts
            .binary_search_by(|d| {
                d.name
                    .as_str()
                    .cmp(target.tag)
                    .then(d.remote.as_str().cmp(target.remote))
            })
            .map_or_else(
                |_| String::new(),
                |at| snapshot.tag_drifts[at].commit.to_hex(),
            )
    }

    /// Whether the entry at `at` is one of `names`, read as the stand-in
    /// names it (`ops::stand_in::Rows`): `Entry::full` where there is one —
    /// a stash entry's commit —, the name otherwise. How a row shows as gone
    /// while its delete is out (`NavSectionModel::set_hidden`).
    pub(super) fn is_named(&self, at: usize, names: &[String]) -> bool {
        self.entry(at).is_some_and(|of| {
            let full = of.full();
            let key = match full.as_str() {
                "" => of.name(),
                full => full,
            };
            names.iter().any(|named| named == key)
        })
    }

    /// How many entries `names` covers. The early return keeps the scan
    /// off every arrange of a tag section while no delete stands.
    pub(super) fn named_count(&self, names: &[String]) -> usize {
        if names.is_empty() {
            return 0;
        }
        (0..self.len())
            .filter(|at| self.is_named(*at, names))
            .count()
    }

    /// The same status as one list of paths ([`Bucket::Whole`]).
    pub(super) fn whole_files(
        status: impl Into<Arc<platitude_core::status::WorktreeStatus>>,
    ) -> Self {
        let status = status.into();
        let mut order: Vec<FileAt> = (0..status.items.len())
            .map(|at| FileAt {
                bucket: Bucket::Whole,
                at: at as u32,
            })
            .collect();
        by_path(&mut order, &status);
        Self::Files { status, order }
    }

    /// The rows of `status` under their headings: handed the status as it
    /// was sent, shared, or one of the caller's own.
    pub(super) fn files(status: impl Into<Arc<platitude_core::status::WorktreeStatus>>) -> Self {
        let status = status.into();
        let mut order = Vec::new();
        // The heading being filled and where its rows began: buckets
        // sharing a `Bucket::run` are sorted as one list once it is whole.
        let (mut run, mut from) = (None, 0);
        for bucket in Bucket::SHOWN {
            if Some(bucket.run()) != run {
                by_path(&mut order[from..], &status);
                (run, from) = (Some(bucket.run()), order.len());
            }
            for (at, item) in status.items.iter().enumerate() {
                if bucket.holds(item) {
                    order.push(FileAt {
                        bucket,
                        at: at as u32,
                    });
                }
            }
        }
        by_path(&mut order[from..], &status);
        Self::Files { status, order }
    }
}

/// Puts one heading's rows in path order. git lists untracked entries
/// after the sorted tracked ones, so unsorted, new files sit at the foot
/// of the unstaged heading and staging one moves it.
fn by_path(rows: &mut [FileAt], status: &platitude_core::status::WorktreeStatus) {
    let path_of = |row: &FileAt| {
        status
            .items
            .get(row.at as usize)
            .map_or("", platitude_core::status::StatusItem::path)
    };
    rows.sort_by(|a, b| path_of(a).cmp(path_of(b)));
}

/// One file row: its bucket and its index into the status.
pub(super) struct FileAt {
    bucket: Bucket,
    at: u32,
}

/// Which of git's four answers a file row came out of.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Bucket {
    Conflicts,
    Unstaged,
    Untracked,
    Staged,
    /// Every changed path once, whichever sides it changed on — how
    /// another worktree's changes are shown, since the stage split
    /// belongs to that worktree's index (デザイン規約 §別の worktree を読む).
    Whole,
}

impl Bucket {
    /// GitKraken display order. Buckets sharing a heading must stand next
    /// to each other: `files` closes a heading the moment `run` changes.
    const SHOWN: [Self; 4] = [
        Self::Conflicts,
        Self::Unstaged,
        Self::Untracked,
        Self::Staged,
    ];

    /// Whether an entry belongs in this bucket — the same test as
    /// `WorktreeStatus`'s four iterators (held together by the test at
    /// the foot).
    fn holds(self, item: &platitude_core::status::StatusItem) -> bool {
        use platitude_core::status::StatusItem;
        match (self, item) {
            (Self::Whole, _)
            | (Self::Conflicts, StatusItem::Unmerged { .. })
            | (Self::Untracked, StatusItem::Untracked { .. }) => true,
            (Self::Unstaged, StatusItem::Tracked { unstaged, .. }) => *unstaged != '.',
            (Self::Staged, StatusItem::Tracked { staged, .. }) => *staged != '.',
            _ => false,
        }
    }

    /// What the row routes diffs and staging by. `Whole` has none of its
    /// own — the side is the entry's ([`Self::routing_of`]).
    pub(super) fn routing(self) -> &'static str {
        use crate::encode::Routing;
        match self {
            Self::Conflicts => Routing::Conflicts,
            Self::Unstaged | Self::Whole => Routing::Unstaged,
            Self::Untracked => Routing::Untracked,
            Self::Staged => Routing::Staged,
        }
        .word()
    }

    /// The same for a `Whole` row: the index where anything is staged,
    /// the worktree otherwise — the nearer answer to what the worktree
    /// has.
    pub(super) fn routing_of(self, item: &platitude_core::status::StatusItem) -> &'static str {
        use crate::encode::Routing;
        use platitude_core::status::StatusItem;
        match (self, item) {
            (Self::Whole, StatusItem::Unmerged { .. }) => Routing::Conflicts.word(),
            (Self::Whole, StatusItem::Untracked { .. }) => Routing::Untracked.word(),
            (Self::Whole, StatusItem::Tracked { staged, .. }) if *staged != '.' => {
                Routing::Staged.word()
            }
            (Self::Whole, StatusItem::Tracked { .. }) => Routing::Unstaged.word(),
            _ => self.routing(),
        }
    }

    /// The run the pane shows it in — where an untracked file counts as
    /// unstaged, while `routing` keeps the real answer.
    pub(super) fn run(self) -> crate::encode::Run {
        use crate::encode::Run;
        match self {
            Self::Conflicts => Run::Conflicts,
            Self::Unstaged | Self::Untracked => Run::Unstaged,
            Self::Staged => Run::Staged,
            Self::Whole => Run::Whole,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Entry<'a> {
    Local(&'a platitude_core::session::BranchItem),
    Remote(&'a platitude_core::session::BranchItem),
    Tag(&'a platitude_core::session::TagItem),
    Stash(&'a platitude_core::stash::StashEntry),
    Worktree {
        entry: &'a platitude_core::worktrees::WorktreeEntry,
        /// The worktree this window is showing, spelled the way
        /// `path` is compared (`session::same_path_key`).
        current: &'a str,
    },
    File {
        item: &'a platitude_core::status::StatusItem,
        bucket: Bucket,
    },
}

impl<'a> Entry<'a> {
    /// What git calls it, before any indenting takes it apart.
    pub(super) fn name(self) -> &'a str {
        match self {
            Self::Local(branch) | Self::Remote(branch) => &branch.short,
            Self::Tag(tag) => &tag.short,
            // A stash shows its message; its commit rides in `full`.
            Self::Stash(stash) => &stash.message,
            Self::Worktree { entry, .. } => leaf_of(&entry.path),
            Self::File { item, .. } => item.path(),
        }
    }

    /// What the row is known by, where that is not what it shows: a
    /// worktree's path, a file's, and a stash's commit — not the place git
    /// lists it at (`stash@{1}`), which every entry put on or taken off above
    /// it moves, so a row, a click, a box or a menu door keyed by it would
    /// stand on another entry after a read. A ref has none until the tree
    /// writes one (`field`).
    pub(super) fn full(self) -> Value<'a> {
        match self {
            Self::Local(_) | Self::Remote(_) | Self::Tag(_) => Value::Said(""),
            Self::Stash(stash) => Value::Spelled(stash.oid.to_hex()),
            Self::Worktree { entry, .. } => Value::Said(&entry.path),
            Self::File { item, .. } => Value::Said(item.path()),
        }
    }

    /// The name the row goes by, drawn or not (`NavItemDelegate.fullName`).
    pub(super) fn known_as(self) -> Value<'a> {
        match self.full() {
            full if full.as_str().is_empty() => Value::Said(self.name()),
            full => full,
        }
    }
}

/// The last segment of a worktree path, cut where the platform ends a
/// folder (`urlpath::path_leaf`).
fn leaf_of(path: &str) -> &str {
    crate::urlpath::path_leaf(path)
}
/// A remote branch is looked up by its name over there, so `origin/main`
/// matches a PR on `main` — read as the writes read the row
/// (`remote::Owners::branch_of`): `my/fork/main` is `main` on remote
/// `my/fork`. A row no one remote owns is on no remote to hold a PR.
pub(super) fn pr_key(
    short: &str,
    owners: Option<&platitude_core::remote::Owners>,
) -> Option<String> {
    owners?.branch_of(short).map(|far| far.branch)
}

/// The letters git reports for one file row. A mode-only change keeps
/// git's `M` like any other change, not a mark of its own (GitKraken,
/// git-gui and Fork do not tell them apart either; only SmartGit does).
pub(super) fn letters_of(item: &platitude_core::status::StatusItem, bucket: Bucket) -> String {
    use platitude_core::status::StatusItem;
    match (item, bucket) {
        (StatusItem::Unmerged { ours, theirs, .. }, _) => format!("{ours}{theirs}"),
        (StatusItem::Tracked { unstaged, .. }, Bucket::Unstaged) => unstaged.to_string(),
        (StatusItem::Tracked { staged, .. }, Bucket::Staged) => staged.to_string(),
        (StatusItem::Untracked { .. }, _) => "?".to_string(),
        // The index's letter where it has one (デザイン規約 §別の worktree を読む).
        (
            StatusItem::Tracked {
                staged, unstaged, ..
            },
            Bucket::Whole,
        ) => match *staged == '.' {
            true => unstaged,
            false => staged,
        }
        .to_string(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::testkit::*;
    use super::*;

    /// `holds` re-asks core's four iterators one entry at a time (so a row
    /// can name its bucket); this keeps the two in step.
    #[test]
    fn a_bucket_holds_what_core_says_it_holds() {
        let status = pending();
        for (bucket, theirs) in [
            (Bucket::Conflicts, status.conflicted().collect::<Vec<_>>()),
            (Bucket::Unstaged, status.unstaged().collect()),
            (Bucket::Untracked, status.untracked().collect()),
            (Bucket::Staged, status.staged().collect()),
        ] {
            let ours: Vec<_> = status.items.iter().filter(|i| bucket.holds(i)).collect();
            assert_eq!(
                ours,
                theirs,
                "{} does not hold what core puts in it",
                bucket.routing(),
            );
        }
    }

    /// Another worktree's list: every path once, with the index's letter where
    /// it has one. The fixture's `MM` `src/b.txt` is the case that matters.
    #[test]
    fn a_worktrees_list_holds_every_path_once() {
        let status = pending();
        let Source::Files { order, .. } = Source::whole_files(status.clone()) else {
            panic!("whole_files builds a file source");
        };
        assert_eq!(
            order.len(),
            status.items.len(),
            "one row per path, whatever sides it changed on"
        );
        let letters: Vec<String> = order
            .iter()
            .map(|at| {
                let item = &status.items[at.at as usize];
                letters_of(item, at.bucket)
            })
            .collect();
        // Path order: a.txt (conflicted), c.txt (untracked), d.txt
        // (staged rename), src/b.txt (both sides — the index's letter).
        assert_eq!(letters, vec!["UU", "?", "R", "M"]);
        let sides: Vec<&str> = order
            .iter()
            .map(|at| at.bucket.routing_of(&status.items[at.at as usize]))
            .collect();
        assert_eq!(
            sides,
            vec!["conflicts", "untracked", "staged", "staged"],
            "a path on both sides opens the index's, which holds the newer bytes"
        );
    }

    /// The unstaged heading joins git's tracked and untracked lists, each
    /// sorted on its own (`by_path`).
    #[test]
    fn a_heading_lists_its_files_by_name_whichever_bucket_they_came_from() {
        use platitude_core::status::{StatusItem, WorktreeStatus};
        let under = |source: &Source, run: &str| -> Vec<String> {
            (0..source.len())
                .filter_map(|at| source.entry(at))
                .filter_map(|of| match of {
                    Entry::File { item, bucket } if bucket.run().word() == run => {
                        Some(item.path().to_string())
                    }
                    _ => None,
                })
                .collect()
        };
        let edited = WorktreeStatus {
            items: vec![
                tracked('.', 'M', ".idea/gradle.xml"),
                tracked('.', 'M', ".idea/misc.xml"),
                StatusItem::Untracked {
                    path: ".idea/kotlinc.xml".to_string(),
                },
            ],
            ..Default::default()
        };
        let all_staged = WorktreeStatus {
            items: vec![
                tracked('M', '.', ".idea/gradle.xml"),
                tracked('A', '.', ".idea/kotlinc.xml"),
                tracked('M', '.', ".idea/misc.xml"),
            ],
            ..Default::default()
        };

        let listed = under(&Source::files(edited), "unstaged");
        assert_eq!(
            listed,
            [".idea/gradle.xml", ".idea/kotlinc.xml", ".idea/misc.xml"]
        );
        assert_eq!(
            listed,
            under(&Source::files(all_staged), "staged"),
            "staging the untracked file must not move it in the list",
        );
    }
}
