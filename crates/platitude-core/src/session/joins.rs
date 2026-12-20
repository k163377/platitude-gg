//! The ref joins behind the sidebar snapshot and the row chips, and the
//! per-listing lookups they share.
//!
//! Who holds a branch (another worktree, the green frame and the tree
//! mark) is matched here once for both: a row and a chip deciding it
//! apart could have the chip offer a move the row refuses.

use super::*;

/// The per-listing lookups the two ref joins share, built once so neither
/// of them scans the listing from inside a loop (internal-docs/性能.md §設計規則;
/// the cost otherwise is in ci/baseline/refs-join-windows-x64.md).
pub(super) struct RefJoins<'a> {
    remotes: refs::RemoteBranches<'a>,
    /// Remote branches whose chip a local branch already carries.
    folded: std::collections::HashSet<&'a str>,
    /// Where each tag this repository holds points, by short name.
    tag_commit: HashMap<&'a str, Oid>,
    /// Where each local branch points, by refname — for the one upstream
    /// the remote index cannot answer, a branch here (`remote = .`).
    local_commit: HashMap<&'a str, Oid>,
    held: &'a WorktreeHolders,
}

/// What the worktrees other than this session's are standing on, as
/// of the last worktree read. Joined with the refs here, in core
/// (`BranchItem::held_elsewhere`, `RefLabel::held_elsewhere`): in the app
/// the `NavItem` fields are what every row carries, so a join there would
/// grow every row for one bit.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct WorktreeHolders {
    /// The branches they have out, by short name, each with whether the
    /// worktree holding it is locked. One map rather than two sets, so a name
    /// cannot be locked without being held.
    pub branches: std::collections::HashMap<String, bool>,
    /// The worktrees standing on no branch. These carry their commit, since
    /// only the worktree listing names it — which is also why the walk is
    /// told about them (`WalkInputs::starts`).
    pub detached: Vec<DetachedCheckout>,
}

/// One worktree standing on no branch. `name` is what its WORKTREES
/// row shows (`shown_name`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetachedCheckout {
    pub oid: Oid,
    pub name: crate::Name,
    pub locked: bool,
    /// Where it is, as [`same_path_key`] spells it — what a removal under
    /// way names it by (`session::leaving`).
    pub path: String,
    /// The repository's own worktree (`WorktreeEntry::main`), whose chip
    /// wears the house (`RefLabel::main`).
    pub main: bool,
}

impl<'a> RefJoins<'a> {
    pub(super) fn new(refs: &'a [RefEntry], held: &'a WorktreeHolders) -> Self {
        let remotes = refs::RemoteBranches::index(refs);
        let folded = remotes.folded_into_local(refs);
        let tag_commit = refs
            .iter()
            .filter(|r| r.kind == RefNamespace::Tag)
            .map(|r| (r.short.as_str(), r.commit_oid()))
            .collect();
        let local_commit = refs
            .iter()
            .filter(|r| r.kind == RefNamespace::LocalBranch)
            .map(|r| (r.name.as_str(), r.commit_oid()))
            .collect();
        Self {
            remotes,
            folded,
            tag_commit,
            local_commit,
            held,
        }
    }

    /// The commit a local branch's configured upstream stands on, or
    /// `None` where it has none or the ref it names is not in the listing
    /// — the reference point of `branch --delete` (`BranchItem::upstream_oid`).
    fn upstream_commit(&self, r: &RefEntry) -> Option<Oid> {
        if let Some(remote) = self.remotes.spoken_for(r) {
            return Some(remote.commit_oid());
        }
        let up = r.upstream.as_deref()?;
        self.local_commit.get(up).copied()
    }

    /// The upstream this branch is configured for while nothing in the
    /// listing answers to that name, shortened the way the row says it;
    /// empty otherwise. git's `[gone]` is one such — no ref by the name —,
    /// an upstream fetched outside the remote branches another: git has
    /// its ref, the listing does not hold it.
    fn upstream_gone(&self, r: &RefEntry) -> crate::Name {
        let Some(up) = r.upstream.as_deref() else {
            return crate::Name::default();
        };
        if self.remotes.spoken_for(r).is_some() || self.local_commit.contains_key(up) {
            return crate::Name::default();
        }
        let short = up
            .strip_prefix("refs/remotes/")
            .or_else(|| up.strip_prefix("refs/heads/"))
            .unwrap_or(up);
        crate::Name::from(short)
    }

    /// The branch here this one is configured against while the listing
    /// has it (`BranchItem::upstream_local`); empty otherwise.
    fn upstream_local(&self, r: &RefEntry) -> crate::Name {
        let Some(up) = r.upstream.as_deref() else {
            return crate::Name::default();
        };
        if !r.upstream_is_here() || !self.local_commit.contains_key(up) {
            return crate::Name::default();
        }
        crate::Name::from(up.trim_prefix("refs/heads/"))
    }

    fn held_elsewhere(&self, r: &RefEntry) -> bool {
        self.holder_of(r).is_some()
    }

    /// Whether the worktree holding this branch is locked — the chip's padlock
    /// (`RefChip.hasLock`).
    fn held_locked(&self, r: &RefEntry) -> bool {
        self.holder_of(r) == Some(true)
    }

    /// `Some(locked)` while another worktree has this branch out.
    fn holder_of(&self, r: &RefEntry) -> Option<bool> {
        if r.kind != RefNamespace::LocalBranch {
            return None;
        }
        self.held.branches.get(r.short.as_str()).copied()
    }

    fn detached(&self) -> &[DetachedCheckout] {
        &self.held.detached
    }

    fn beside(&self, refs: &[RefEntry]) -> Beside {
        let folded = refs
            .iter()
            .filter(|r| r.kind == RefNamespace::LocalBranch)
            .filter_map(|local| {
                let remote = self.remotes.folded_counterpart(local)?;
                Some((local.short.clone(), remote.short.clone()))
            })
            .collect();
        let trees = self.detached().iter();
        Beside {
            folded,
            trees: trees
                .map(|tree| (tree.oid, tree.name.clone(), tree.path.clone()))
                .collect(),
        }
    }
}

/// Builds the per-commit label chips from a refs listing and what the
/// remotes carry under `refs/tags/`.
///
/// A branch and its remote get one chip where the remote folds into it
/// ([`refs::RemoteBranches::folded_counterpart`]). The cloud badge says the
/// remote is on the row, on every branch level with its upstream, folded
/// or not ([`refs::RemoteBranches::level_counterpart`]). Tags fold only
/// when both sides point at the same commit: a drifted tag stands on both
/// rows with no cloud on either, while the sidebar keeps the wider reading
/// (`build_snapshot`; デザイン規約「雲が答えている問いは、グラフとサイドバーで違う」).
///
/// HEAD's marks are `head`'s ([`LabelIndex::marked_from`]), not the
/// listing's `%(HEAD)`: a listing that marks no ref (a HEAD on no branch,
/// or a branch with no commits) is told its HEAD by a second process, which
/// may have seen HEAD move since.
///
/// Every chip there is, hidden or not: what a row wears is cut as it is
/// drawn ([`LabelIndex::labels_of`]).
pub(super) fn build_label_map(
    refs: &[RefEntry],
    head: &HeadState,
    remote_tags: &RemoteTagIndex,
    joins: &RefJoins<'_>,
) -> LabelIndex {
    let marks = HeadMarks::of(head);
    let mut pairs: Vec<(Oid, RefLabel)> = Vec::with_capacity(refs.len());
    for r in refs {
        if r.kind == RefNamespace::RemoteBranch && joins.folded.contains(r.name.as_str()) {
            continue;
        }
        let kind = match r.kind {
            RefNamespace::LocalBranch => LabelKind::LocalBranch,
            RefNamespace::RemoteBranch => LabelKind::RemoteBranch,
            RefNamespace::Tag => LabelKind::Tag,
        };
        let has_remote = match r.kind {
            RefNamespace::LocalBranch => joins.remotes.level_counterpart(r).is_some(),
            RefNamespace::Tag => remote_tags.agrees_at(&r.short, r.commit_oid()),
            RefNamespace::RemoteBranch => false,
        };
        pairs.push((
            r.commit_oid(),
            RefLabel {
                text: r.short.clone(),
                kind,
                has_remote,
                is_head: r.kind == RefNamespace::LocalBranch && marks.on_branch(&r.short),
                here: r.kind != RefNamespace::RemoteBranch,
                remote: String::new(),
                held_elsewhere: joins.held_elsewhere(r),
                locked: joins.held_locked(r),
                main: false,
            },
        ));
    }
    for (name, readings) in remote_tags.names() {
        let local = joins.tag_commit.get(name).copied();
        for reading in readings {
            if local == Some(reading.commit) {
                continue;
            }
            pairs.push((
                reading.commit,
                RefLabel {
                    text: name.into(),
                    kind: LabelKind::Tag,
                    // No cloud where the name is held here: this row is
                    // then the far half of a drift.
                    has_remote: local.is_none(),
                    is_head: false,
                    here: false,
                    remote: reading
                        .remotes
                        .iter()
                        .map(|c| c.remote.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                    held_elsewhere: false,
                    locked: false,
                    main: false,
                },
            ));
        }
    }
    if head.detached
        && let Some(oid) = head.oid
    {
        pairs.push((oid, RefLabel::detached_head()));
    }
    // Worktrees on no branch only: one with a branch is said by that
    // branch's chip (`held_elsewhere`), and this session's own is the
    // marker above.
    for worktree in joins.detached() {
        pairs.push((
            worktree.oid,
            RefLabel {
                text: worktree.name.clone(),
                kind: LabelKind::Worktree,
                has_remote: false,
                is_head: false,
                here: true,
                remote: String::new(),
                // This chip names no branch; its green frame comes from
                // its kind.
                held_elsewhere: false,
                locked: worktree.locked,
                main: worktree.main,
            },
        ));
    }
    LabelIndex::marked_from(pairs, head, joins.beside(refs))
}

/// Fingerprint of which paths status reported, in which state — not
/// ahead/behind, which a fetch moves and which say nothing about line
/// endings — and of every change in the working tree as it stands on
/// disk: its length and modification time, a stat each. Status prints no
/// line for what a working-tree change now holds, so a file already
/// modified (or untracked) and saved over again — another editor, a
/// terminal — prints the same line, and the line-ending marks read off
/// its patch would go on describing the bytes it had
/// (`RepoSession::settle_eol_marks`). A change on the index side alone
/// cannot move without its status line moving, so it is not looked at.
pub(super) fn status_key(workdir: &std::path::Path, status: &WorktreeStatus) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for item in &status.items {
        item.hash(&mut hasher);
        let in_tree = match item {
            crate::status::StatusItem::Tracked { unstaged, .. } => *unstaged != '.',
            crate::status::StatusItem::Unmerged { .. }
            | crate::status::StatusItem::Untracked { .. } => true,
        };
        if !in_tree {
            continue;
        }
        // A file gone from the tree hashes as nothing: its status line
        // already says so.
        std::fs::metadata(workdir.join(item.path()))
            .ok()
            .map(|meta| (meta.len(), meta.modified().ok()))
            .hash(&mut hasher);
    }
    hasher.finish()
}

/// The two fingerprints of one listing: whether to walk again, and whether
/// to rebuild the snapshot and the chip map. `git for-each-ref` lists in
/// refname order, so equal listings hash equal.
///
/// The joins are gated on `listing`, never on `walk`: gated on the
/// positions alone, a write that moves no ref never reaches the screen
/// (`Set upstream…` writes two config keys —
/// `session_integration::rebuild::setting_an_upstream_rebuilds_what_the_rows_read`).
/// They are built only on a tick it moved: built every tick, they are a
/// quiet tick's dominant cost on a large repository (`refs_join_at_scale`).
pub(super) struct RefsKeys {
    /// Where every ref points and where HEAD is — whether the walk runs
    /// again. Nothing else goes in: re-walking for a chip-only change
    /// repaints the graph over nothing.
    pub walk: u64,
    /// That and the rest of each entry — whether the joins are rebuilt
    /// (`join_key`).
    pub listing: u64,
}

pub(super) fn refs_keys(refs: &[RefEntry], head: &HeadState) -> RefsKeys {
    use std::hash::{Hash, Hasher};
    let mut walk = std::collections::hash_map::DefaultHasher::new();
    // The rest the joins read. `short` and `kind` derive from `name`, so
    // hashing the name covers them.
    let mut rest = std::collections::hash_map::DefaultHasher::new();
    for entry in refs {
        entry.name.hash(&mut walk);
        entry.target.hash(&mut walk);
        entry.peeled.hash(&mut walk);
        entry.upstream.hash(&mut rest);
        entry.is_head.hash(&mut rest);
        entry.created_unix.hash(&mut rest);
        entry.counts.hash(&mut rest);
        entry.tracks.hash(&mut rest);
        entry.merge.hash(&mut rest);
    }
    head.branch.hash(&mut walk);
    head.oid.hash(&mut walk);
    head.detached.hash(&mut walk);
    let walk = walk.finish();
    let mut listing = std::collections::hash_map::DefaultHasher::new();
    walk.hash(&mut listing);
    rest.finish().hash(&mut listing);
    RefsKeys {
        walk,
        listing: listing.finish(),
    }
}

/// Everything the two joins read: the [`RefsKeys::listing`] key, not the
/// walk's, and the inputs that move no ref. The remote-tag index and the
/// worktree holders come in as generation counters, so this stays O(1).
pub(super) fn join_key(
    listing: u64,
    remote_tags_gen: u64,
    worktrees_gen: u64,
    remotes: &remote::Remotes,
) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    listing.hash(&mut hasher);
    remote_tags_gen.hash(&mut hasher);
    // A worktree taken or given back moves no ref.
    worktrees_gen.hash(&mut hasher);
    // The remotes' names, URLs, refspecs and every mark ride in the
    // snapshot and move no ref. Left out, a refresh where only a mark moved
    // reads as the same input, the held snapshot goes out again, and the
    // sidebar keeps the mark on its old row — or a row its old owner.
    remotes.marks.hash(&mut hasher);
    for r in &remotes.list {
        r.name.hash(&mut hasher);
        r.fetch_url.hash(&mut hasher);
        r.fetch.hash(&mut hasher);
    }
    hasher.finish()
}

/// A remote branch's row: the branch measured against this reading, and its
/// counts — the opened row draws them beside it (デザイン規約 §左メニューの所作).
fn remote_item(r: &RefEntry, joins: &RefJoins<'_>) -> BranchItem {
    BranchItem {
        short: r.short.clone(),
        full: r.name.clone(),
        oid: r.commit_oid(),
        has_remote: true,
        is_head: false,
        upstream: crate::Name::default(),
        upstream_gone: crate::Name::default(),
        upstream_local: crate::Name::default(),
        upstream_here: false,
        upstream_oid: None,
        upstream_drifted: false,
        // Nobody's checkout. Whether the branch a `switch` here
        // would create is held is `RefRowMenu`'s question.
        held_elsewhere: false,
        tracked_by: joins
            .remotes
            .tracked_by(r)
            .map(|local| local.short.clone())
            .unwrap_or_default(),
        counts: joins
            .remotes
            .tracked_by(r)
            .map(|local| local.counts)
            .unwrap_or_default(),
    }
}

/// What each local branch of the listing tracks, in branch name order —
/// only those whose upstream git names (`RefsSnapshot::upstream_keys`).
fn upstream_keys_of(refs: &[RefEntry]) -> Vec<(crate::Name, crate::remote::UpstreamKeys)> {
    let text = |name: &Option<crate::Name>| name.as_deref().map(str::to_string);
    let mut tracks: Vec<_> = refs
        .iter()
        .filter(|r| {
            r.kind == RefNamespace::LocalBranch && (r.tracks.is_some() || r.merge.is_some())
        })
        .map(|r| {
            let keys = crate::remote::UpstreamKeys {
                remote: text(&r.tracks),
                merge: text(&r.merge),
            };
            (r.short.clone(), keys)
        })
        .collect();
    tracks.sort_by(|a, b| a.0.cmp(&b.0));
    // The snapshot lives as long as the repository is open, as its other
    // lists do (`build_snapshot`).
    tracks.shrink_to_fit();
    tracks
}

/// Builds the sorted sidebar snapshot. Tags only a remote has are listed
/// too, and a name on both sides is listed once — which commits the sides
/// point at is the graph's to say.
pub(super) fn build_snapshot(
    refs: &[RefEntry],
    head: &HeadState,
    remote_tags: &std::sync::Arc<RemoteTagIndex>,
    joins: &RefJoins<'_>,
) -> RefsSnapshot {
    let mut snapshot = RefsSnapshot {
        head: Some(head.clone()),
        // Carried on for the tag rows, which open on which remotes have
        // them (`RefsSnapshot::remote_tags`).
        remote_tags: std::sync::Arc::clone(remote_tags),
        upstream_keys: upstream_keys_of(refs),
        ..Default::default()
    };
    for r in refs {
        match r.kind {
            RefNamespace::LocalBranch => {
                // `upstream_drifted` is the same co-location the graph's
                // cloud reads (`RemoteBranches::level_counterpart`).
                let spoken = joins.remotes.spoken_for(r);
                snapshot.locals.push(BranchItem {
                    short: r.short.clone(),
                    full: r.name.clone(),
                    oid: r.commit_oid(),
                    has_remote: spoken.is_some(),
                    is_head: r.is_head,
                    upstream: spoken.map(|u| u.short.clone()).unwrap_or_default(),
                    upstream_gone: joins.upstream_gone(r),
                    upstream_local: joins.upstream_local(r),
                    upstream_here: r.upstream_is_here(),
                    upstream_oid: joins.upstream_commit(r),
                    upstream_drifted: spoken.is_some_and(|u| u.commit_oid() != r.commit_oid()),
                    held_elsewhere: joins.held_elsewhere(r),
                    // Only a remote row is tracked by a branch.
                    tracked_by: crate::Name::default(),
                    counts: r.counts,
                });
            }
            RefNamespace::RemoteBranch => snapshot.remotes.push(remote_item(r, joins)),
            RefNamespace::Tag => snapshot.tags.push(TagItem {
                short: r.short.clone(),
                oid: r.commit_oid(),
                annotated: r.peeled.is_some(),
                created_unix: r.created_unix,
                has_remote: remote_tags.carries(&r.short),
                here: true,
            }),
        }
    }
    for (name, readings) in remote_tags.names() {
        if let Some(here) = joins.tag_commit.get(name).copied() {
            // Held on both sides and already listed: collect the remotes
            // holding it elsewhere, which turn the menu's push into a
            // leased overwrite (`TagDrift`).
            for reading in readings.iter().filter(|r| r.commit != here) {
                snapshot
                    .tag_drifts
                    .extend(reading.remotes.iter().map(|carrier| TagDrift {
                        name: name.into(),
                        remote: carrier.remote.clone(),
                        commit: reading.commit,
                    }));
            }
            continue;
        }
        // Remotes that disagree still name one tag: the sidebar answers
        // "does this name exist".
        let Some(reading) = readings.first() else {
            continue;
        };
        snapshot.tags.push(TagItem {
            short: name.into(),
            oid: reading.commit,
            annotated: reading.annotated(),
            // An advertisement carries no date, so these sort last.
            created_unix: 0,
            has_remote: true,
            here: false,
        });
    }
    snapshot.locals.sort_by(|a, b| a.short.cmp(&b.short));
    snapshot.remotes.sort_by(|a, b| a.short.cmp(&b.short));
    // Tags newest-first (product decision).
    snapshot.tags.sort_by(|a, b| {
        b.created_unix
            .cmp(&a.created_unix)
            .then(a.short.cmp(&b.short))
    });
    // Pushed lists hold up to twice their room, and this snapshot lives as
    // long as the repository is open (ci/baseline/code-costs-windows-x64.md
    // §メモリの形).
    snapshot.locals.shrink_to_fit();
    snapshot.remotes.shrink_to_fit();
    snapshot.tags.shrink_to_fit();
    // After the sort: the index holds positions.
    snapshot.index_tags();
    snapshot.index_locals();
    // Sorted for the menu's lookup by name and remote.
    snapshot
        .tag_drifts
        .sort_by(|a, b| a.name.cmp(&b.name).then(a.remote.cmp(&b.remote)));
    snapshot.tag_drifts.shrink_to_fit();
    snapshot
}

/// What feeds the joins.
impl RepoSession {
    /// Files away which branches the *other* worktrees have out, and
    /// says so to the ref joins by bumping their generation. This window's
    /// own is left out: marking it would mark the row every reader stands on.
    ///
    /// Answers which reads have to run again; the caller asks for them at
    /// once, since a session's first worktree read lands after its first
    /// refs read: left to the next poll tick, a tab just opened would draw
    /// no "held elsewhere" mark until then.
    ///
    /// The heads record is the caller's (`relay::note_worktree_heads`): a
    /// listing in hand noted again (`RepoSession::note_worktrees_going`) is
    /// older than what the carried pass may have written since, and would
    /// drop the row of a worktree that has committed.
    pub(super) fn note_worktree_holders(
        &self,
        worktrees: &[crate::worktrees::WorktreeEntry],
        workdir: &Path,
    ) -> WorktreeNews {
        let here = same_path_key(&workdir.to_string_lossy());
        let mine = worktrees
            .iter()
            .filter(|w| !w.bare && same_path_key(&w.path) != here);
        let mut fresh = WorktreeHolders::default();
        for worktree in mine {
            match &worktree.branch {
                Some(branch) => {
                    fresh.branches.insert(branch.clone(), worktree.locked);
                }
                // Only a bare entry lacks a `HEAD` line, and bare ones are
                // filtered out above. A rebase or bisect standing there keeps
                // its branch to that worktree, as git counts it.
                None => {
                    if let Some(kept) = &worktree.kept {
                        fresh.branches.insert(kept.branch.clone(), worktree.locked);
                    }
                    if let Some(oid) = worktree
                        .head_hex
                        .as_deref()
                        .and_then(|hex| Oid::from_hex_str(hex.trim()).ok())
                    {
                        fresh.detached.push(DetachedCheckout {
                            oid,
                            name: shown_name(&worktree.path),
                            locked: worktree.locked,
                            path: same_path_key(&worktree.path),
                            main: worktree.main,
                        });
                    }
                }
            }
        }
        // Sorted: the listing comes in `.git/worktrees/` order, and a list
        // that merely came back reshuffled must not compare different and
        // re-walk the history (below).
        fresh
            .detached
            .sort_by(|a, b| a.oid.cmp(&b.oid).then_with(|| a.name.cmp(&b.name)));
        let mut held = relock(&self.worktree_holders);
        if **held == fresh {
            return WorktreeNews::default();
        }
        // Re-walk only for the detached worktrees, which the walk names
        // itself; a branch taken or given back changes chips alone.
        let news = WorktreeNews {
            joins: true,
            walk: held.detached != fresh.detached,
        };
        *held = Arc::new(fresh);
        self.worktree_gen.fetch_add(1, Ordering::SeqCst);
        news
    }

    /// The set as the last worktree read left it.
    pub(super) fn worktree_holders(&self) -> Arc<WorktreeHolders> {
        Arc::clone(&relock(&self.worktree_holders))
    }
}

/// What a worktree read changed, and so which reads have to run again —
/// two answers, because a join is a pass over a listing in hand and the
/// walk is a git process over the whole history.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct WorktreeNews {
    /// The marks and the chips: something a worktree holds moved.
    pub(super) joins: bool,
    /// A worktree standing on no branch moved; those commits are in the graph
    /// only because the walk names them (`WalkInputs::starts`).
    pub(super) walk: bool,
}

/// The last segment of a worktree's path — what its WORKTREES row
/// shows (`models::nav`). Cut where the platform ends a folder: off Windows
/// a backslash is a letter of the name.
pub(super) fn shown_name(path: &str) -> crate::Name {
    path.rsplit(std::path::is_separator)
        .find(|part| !part.is_empty())
        .unwrap_or(path)
        .into()
}

/// How two spellings of one folder are compared: git prints worktree
/// paths its own way and the session holds the platform's, which differ
/// in separator (Windows) and in case (Windows, macOS).
pub fn same_path_key(path: &str) -> String {
    path.replace('\\', "/").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::shown_name;

    #[test]
    fn a_folder_is_named_as_the_platform_ends_one() {
        assert_eq!(shown_name("/work/topic"), "topic");
        assert_eq!(
            shown_name(r"/work/we\ird"),
            if cfg!(windows) { "ird" } else { r"we\ird" }
        );
    }
}
