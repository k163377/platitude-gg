use super::*;

impl NavSectionModel {
    /// The line-ending marks on this list's side of the index: a path
    /// changed on both sides has a row in each bucket, each warning about
    /// its own change (`RepoSession::read_eol_marks`). The staged list
    /// reads the index's, the other two the working tree's.
    pub(super) fn eol_marks_here(&self) -> impl Iterator<Item = &platitude_core::session::EolMark> {
        let staged = self.run == Some(crate::encode::Run::Staged);
        self.eol_marks
            .iter()
            .filter(move |mark| mark.staged == staged)
    }

    /// What one row answers for one role — the only place a row's fields
    /// are worked out. `data` and the slots both read it, so the delegate
    /// and automation cannot be told different things.
    #[expect(clippy::too_many_lines)]
    pub(super) fn field<'a>(&self, row: Row<'a>, role: Role) -> Value<'a> {
        let (of, depth, from) = match row {
            Row::Made(item) => {
                return match role {
                    Role::Name => Value::Said(&item.name),
                    Role::Full => Value::Said(&item.full),
                    Role::OidHex => Value::Said(&item.oid_hex),
                    Role::Change => Value::Said(&item.change),
                    Role::Bucket => Value::Said(&item.bucket),
                    Role::Group => Value::Said(&item.group),
                    Role::OrigPath => Value::Said(&item.orig_path),
                    // A folder's rename slot holds its path, so the
                    // name slot is empty.
                    Role::OrigName => Value::Said(""),
                    Role::IsHead => Value::Flag(item.is_head),
                    Role::HasRemote => Value::Flag(item.has_remote),
                    Role::OnlyRemote => Value::Flag(item.only_remote),
                    Role::HasPr => Value::Flag(item.has_pr),
                    Role::EolMark => Value::Flag(item.eol_mark),
                    Role::Depth => Value::Number(item.depth),
                    Role::Folder => Value::Flag(item.folder),
                    // A folder is measured against no upstream.
                    Role::Counts => Value::Counts(platitude_core::AheadBehind::default()),
                    Role::GraphEye => Value::Said(self.graph_eye(&item.full, item.folder)),
                    Role::WontOpen => Value::Said(""),
                };
            }
            Row::Shown { of, depth, from } => (of, depth, from),
        };
        match role {
            Role::Name => Value::Said(Self::shown_name(of, from)),
            Role::Full => match of.full() {
                full if self.tree_named && full.as_str().is_empty() => Value::Said(of.name()),
                full => full,
            },
            Role::Depth => Value::Number(depth),
            Role::Folder => Value::Flag(false),
            Role::OidHex => match of {
                Entry::Local(branch) | Entry::Remote(branch) => Value::Spelled(branch.oid.to_hex()),
                Entry::Tag(tag) => Value::Spelled(tag.oid.to_hex()),
                // The commit makes the row clickable: the details pane
                // then shows the stashed changes.
                Entry::Stash(stash) => Value::Spelled(stash.oid.to_hex()),
                // Where that checkout stands — what a click on the row
                // jumps to. Empty on a bare entry and on one with no
                // commit yet.
                Entry::Worktree { entry, .. } => {
                    Value::Said(entry.head_hex.as_deref().unwrap_or(""))
                }
                Entry::File { .. } => Value::Said(""),
            },
            Role::IsHead => Value::Flag(match of {
                // By the record's `head_name`, not the snapshot's own
                // marker (why: `head_name`).
                Entry::Local(branch) => {
                    platitude_core::offers::is_current_branch(&self.head_name, &branch.short)
                }
                Entry::Remote(_) => false,
                // The worktree this window shows.
                Entry::Worktree { entry, current } => {
                    platitude_core::session::same_path_key(&entry.path) == current
                }
                Entry::Tag(_) | Entry::Stash(_) | Entry::File { .. } => false,
            }),
            Role::HasRemote => Value::Flag(match of {
                Entry::Local(branch) | Entry::Remote(branch) => branch.has_remote,
                // Same badge as a branch, off the fetch's
                // `ls-remote --tags`.
                Entry::Tag(tag) => tag.has_remote,
                Entry::Stash(_) | Entry::Worktree { .. } | Entry::File { .. } => false,
            }),
            Role::OnlyRemote => Value::Flag(matches!(of, Entry::Tag(tag) if !tag.here)),
            Role::HasPr => Value::Flag(match of {
                Entry::Local(branch) => crate::encode::pr_set().contains(branch.short.as_str()),
                Entry::Remote(branch) => pr_key(&branch.short, self.all.owners())
                    .is_some_and(|key| crate::encode::pr_set().contains(&key)),
                Entry::Worktree { entry, .. } => entry
                    .branch
                    .as_deref()
                    .is_some_and(|branch| crate::encode::pr_set().contains(branch)),
                Entry::Tag(_) | Entry::Stash(_) | Entry::File { .. } => false,
            }),
            Role::Change => match of {
                Entry::File { item, bucket } => Value::Spelled(letters_of(item, bucket)),
                // Shares the worktree rows' slot and seat (`item::HELD`).
                // Not while the worktree holding it is being removed.
                Entry::Local(branch)
                    if branch.held_elsewhere
                        && !self
                            .released
                            .iter()
                            .any(|going| going == branch.short.as_str()) =>
                {
                    Value::Said(HELD)
                }
                // The checkout's state, in the shared slot
                // (`item::LOCKED`).
                Entry::Worktree { entry, .. } => Value::Said(if entry.locked {
                    LOCKED
                } else if entry.prunable {
                    PRUNABLE
                } else if entry.main {
                    MAIN
                } else {
                    ""
                }),
                _ => Value::Said(""),
            },
            Role::Bucket => Value::Said(match of {
                Entry::File { item, bucket } => bucket.routing_of(item),
                // A worktree row carries its branch here (empty =
                // detached), which is what the row shows on its right.
                Entry::Worktree { entry, .. } => entry.branch.as_deref().unwrap_or(""),
                // A local branch has no bucket, so the slot carries the
                // upstream it cannot reach — git's `[gone]`. A name, not a
                // flag: the line the row opens says it and the badge draws
                // its state from it, so the two cannot disagree. Empty
                // where the upstream is here or there is none.
                Entry::Local(branch) => branch.upstream_gone.as_str(),
                _ => "",
            }),
            Role::Group => Value::Said(match of {
                Entry::File { bucket, .. } => bucket.run().word(),
                _ => "",
            }),
            Role::OrigPath => Value::Said(match of {
                // A staged rename's old name, which its diff is asked for by
                // beside the new one; a copy has none
                // (`StatusItem::renamed_from`).
                Entry::File {
                    item,
                    bucket: Bucket::Staged,
                } => item.renamed_from().unwrap_or(""),
                // A worktree row's words for its state: the lock's reason,
                // or git's sentence for why it would be pruned. Empty on
                // an ordinary checkout and on a lock given no reason.
                Entry::Worktree { entry, .. } => {
                    if entry.locked {
                        &entry.lock_reason
                    } else if entry.prunable {
                        &entry.prune_reason
                    } else {
                        ""
                    }
                }
                _ => "",
            }),
            // Where a staged rename or copy came from, cut the way this row
            // cuts its name: the folders above spell `from` bytes of the new
            // path, and a source sharing them drops them too
            // (`encode::rename_source`).
            Role::OrigName => Value::Said(match of {
                Entry::File {
                    item: platitude_core::status::StatusItem::Tracked { orig_path, .. },
                    bucket: Bucket::Staged,
                } => crate::encode::rename_source(
                    orig_path.as_deref().unwrap_or(""),
                    of.name(),
                    from,
                ),
                _ => "",
            }),
            Role::EolMark => Value::Flag(matches!(of, Entry::File { item, .. }
                if self.eol_marks_here().any(|mark| mark.path == item.path()))),
            // A local branch carries its own pair; a remote-tracking ref
            // carries the one made against it (`BranchItem::tracked_by`),
            // drawn by the line naming that branch (`NavRowFacts`).
            Role::Counts => Value::Counts(match of {
                Entry::Local(branch) | Entry::Remote(branch) => branch.counts,
                _ => platitude_core::AheadBehind::default(),
            }),
            Role::GraphEye => Value::Said(self.graph_eye(of.known_as().as_str(), false)),
            Role::WontOpen => Value::Said(match of {
                Entry::Worktree { entry, .. } => self.wont_open(entry).unwrap_or(""),
                _ => "",
            }),
        }
    }

    /// Why the worktree `entry` will not open; `None` where nothing says it
    /// will not. A refusal speaks before the listing: one the listing answers
    /// for has gone with it (`hub::Refusals`), so one that is here is newer, or
    /// of what the listing cannot tell.
    fn wont_open(&self, entry: &platitude_core::worktrees::WorktreeEntry) -> Option<&'static str> {
        let listed = || {
            entry.prunable.then_some(if entry.folder_gone {
                crate::hub::FOLDER_GONE
            } else {
                crate::hub::NOT_A_WORKTREE
            })
        };
        self.refusals.why(&entry.path).or_else(listed)
    }

    /// The section's key among the rules (`platitude_core::hiding`); `None`
    /// on a list of files, which no rule is about.
    pub(super) fn graph_section(&self) -> Option<&'static str> {
        use platitude_core::hiding;
        match self.section.as_str() {
            "branches" => Some(hiding::BRANCHES),
            "remotes" => Some(hiding::REMOTES),
            "worktrees" => Some(hiding::WORKTREES),
            "stashes" => Some(hiding::STASHES),
            "tags" => Some(hiding::TAGS),
            _ => None,
        }
    }

    /// The key a rule on `name` goes by — the name its row goes by
    /// (`NavItemDelegate.fullName`), whether the row is drawn or not. A
    /// folder's is its path in the tree with a slash after it, a remote's
    /// own row being the folder of its branches; the section's own, the
    /// heading's, is the folder with no name. `None` for no name otherwise.
    pub(super) fn graph_key(&self, name: &str, folder: bool) -> Option<String> {
        let section = self.graph_section()?;
        match (name.is_empty(), folder) {
            (true, true) => Some(section.to_string()),
            (true, false) => None,
            (false, true) => Some(format!("{section}{name}/")),
            (false, false) if section == platitude_core::hiding::WORKTREES => Some(format!(
                "{section}{}",
                platitude_core::session::same_path_key(name)
            )),
            (false, false) => Some(format!("{section}{name}")),
        }
    }

    /// Every key this section has a row for, filtered and folded ones too —
    /// a remote with no branch listed by its own row's
    /// (`with_branchless_remotes`).
    pub(super) fn graph_keys(&self) -> impl Iterator<Item = String> {
        let branchless = self.branchless_remotes().into_iter();
        (0..self.all.len())
            .filter_map(|at| self.all.entry(at))
            .filter_map(|of| self.graph_key(of.known_as().as_str(), false))
            .chain(branchless.filter_map(|name| self.graph_key(name, true)))
    }

    /// The key a click on `name`'s row puts on the graph past the rules
    /// (`RepoSession::show_hidden`); `None` where nothing it stands on is
    /// hidden. A worktree on a hidden branch went off the graph with the
    /// branch, so that is what brings it back — by the rules as they stand
    /// (`hub::hiding`): the ones these rows are drawn by come with their own
    /// listing, which a branch's rename is not.
    pub(super) fn hidden_key(&self, name: &str) -> Option<String> {
        let hiding = crate::hub::hiding_of(self.tab_id);
        let held = (0..self.all.len()).find_map(|at| match self.all.entry(at) {
            Some(Entry::Worktree { entry, .. }) if entry.path == name => entry.branch.as_deref(),
            _ => None,
        });
        let branch = held.map(|branch| format!("{}{branch}", platitude_core::hiding::BRANCHES));
        branch
            .into_iter()
            .chain(self.graph_key(name, false))
            .find(|key| hiding.hides(key))
    }

    /// What [`Role::GraphEye`] says of `name`, the row drawn or not.
    pub(super) fn graph_eye(&self, name: &str, folder: bool) -> &'static str {
        if self.graph_section().is_none() || (name.is_empty() && !folder) {
            return "";
        }
        // Nothing hidden, as in most repositories: no key is spelled per row.
        let hidden = !self.hiding.is_empty()
            && self
                .graph_key(name, folder)
                .is_some_and(|key| self.hiding.hides(&key));
        if hidden { "hidden" } else { "shown" }
    }
}
