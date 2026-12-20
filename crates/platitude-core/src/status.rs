//! Worktree status: `git status --porcelain=v2 -z --branch -uall`.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::oid::Oid;
use crate::process::{GitCommand, GitExecutor};

/// One entry of porcelain-v2 output. Change codes are git's raw letters
/// (`M`, `T`, `A`, `D`, `R`, `C`, `U`; `.` = unchanged).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum StatusItem {
    /// Ordinary or renamed/copied tracked entry.
    Tracked {
        staged: char,
        unstaged: char,
        path: String,
        /// Original path for renames/copies.
        orig_path: Option<String>,
    },
    /// Conflict entry (`u`); `ours`/`theirs` are the two stage letters.
    Unmerged {
        ours: char,
        theirs: char,
        path: String,
    },
    Untracked {
        path: String,
    },
}

impl StatusItem {
    pub fn path(&self) -> &str {
        match self {
            StatusItem::Tracked { path, .. }
            | StatusItem::Unmerged { path, .. }
            | StatusItem::Untracked { path } => path,
        }
    }

    /// The old name of a staged rename, which its diff and its undoing name
    /// beside the new one. None for a copy (`C`, under
    /// `status.renames=copies`), though git names its source the same way:
    /// that is a live file with rows of its own, and a command given its name
    /// reads or writes that file too.
    pub fn renamed_from(&self) -> Option<&str> {
        match self {
            StatusItem::Tracked {
                staged: 'R',
                orig_path,
                ..
            } => orig_path.as_deref(),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorktreeStatus {
    /// HEAD commit; `None` on an unborn branch.
    pub branch_oid: Option<Oid>,
    /// Current branch name; `None` when detached.
    pub branch_head: Option<String>,
    pub upstream: Option<String>,
    /// How far the branch stands from the upstream — not the tree's file
    /// counts ([`Counts`]). None where git could not compare: no upstream,
    /// or one with no ref here (never fetched, or gone) though it is still
    /// configured.
    pub upstream_counts: Option<crate::AheadBehind>,
    pub items: Vec<StatusItem>,
    /// The paths among `items` that are gitlinks (submodules): porcelain
    /// v2's `<sub>` field opens with `S`. Read off the index entry, so a
    /// submodule whose folder is gone (`.D S...`, measured on 2.55) is one
    /// too.
    pub gitlinks: Vec<String>,
    /// What the index holds where it differs from HEAD, as one number: a
    /// hash of each staged entry's whole `--porcelain=v2` record — its index
    /// mode and blob among it, and its working-tree side too, which moves it
    /// for an edit the index never saw (one more ask, never one missed). The
    /// counts stay put when another git stages another hunk of a file
    /// already staged; this does not — what an amend would make of the
    /// index is asked again on it (`RepoSession::watch_amend`).
    pub staged_print: u64,
}

impl WorktreeStatus {
    /// Where this read saw HEAD, for the session's one record of it
    /// (`session::standing`).
    pub fn head(&self) -> crate::refs::HeadState {
        crate::refs::HeadState::of(self.branch_head.clone(), self.branch_oid)
    }
}

impl WorktreeStatus {
    pub fn staged(&self) -> impl Iterator<Item = &StatusItem> {
        self.items
            .iter()
            .filter(|i| matches!(i, StatusItem::Tracked { staged, .. } if *staged != '.'))
    }

    pub fn unstaged(&self) -> impl Iterator<Item = &StatusItem> {
        self.items
            .iter()
            .filter(|i| matches!(i, StatusItem::Tracked { unstaged, .. } if *unstaged != '.'))
    }

    /// Entries whose change is split across the index and the working
    /// tree (`MM` and friends).
    ///
    /// `git stash push --staged` cannot take these apart: it writes the
    /// entry, then fails to remove the staged half, leaving the entry
    /// behind. A UI that offered it would have to turn these down first
    /// (`stash::PushOptions`).
    pub fn partially_staged(&self) -> impl Iterator<Item = &StatusItem> {
        self.items.iter().filter(|i| {
            matches!(i, StatusItem::Tracked { staged, unstaged, .. }
                     if *staged != '.' && *unstaged != '.')
        })
    }

    pub fn untracked(&self) -> impl Iterator<Item = &StatusItem> {
        self.items
            .iter()
            .filter(|i| matches!(i, StatusItem::Untracked { .. }))
    }

    pub fn conflicted(&self) -> impl Iterator<Item = &StatusItem> {
        self.items
            .iter()
            .filter(|i| matches!(i, StatusItem::Unmerged { .. }))
    }

    pub fn has_conflicts(&self) -> bool {
        self.conflicted().next().is_some()
    }

    pub fn is_dirty(&self) -> bool {
        !self.items.is_empty()
    }

    /// The status a commit of the index leaves behind this one — `None`
    /// where a conflict stands in it, which git takes no commit over.
    ///
    /// `git commit`, amending or not, records the index and writes neither
    /// it nor the working tree. Behind it HEAD holds what the index does,
    /// so every index-side letter goes, and with it the row that had no
    /// other; the working tree's side of each row is measured against that
    /// same index and stands as it was, the untracked files with it. A
    /// rename or copy on the index side takes its old name along; one on
    /// the working tree's side — an intent-to-add entry, which no commit
    /// records — keeps it. Held against real git by
    /// `status_integration::a_commit_leaves_the_status_its_rows_foretell`.
    ///
    /// The branch lines are carried over as they are: where the commit put
    /// HEAD, and how its counts moved, no row says.
    #[must_use]
    pub fn left_by_commit(&self) -> Option<Self> {
        let mut items = Vec::new();
        for item in &self.items {
            match item {
                StatusItem::Unmerged { .. } => return None,
                StatusItem::Untracked { .. } => items.push(item.clone()),
                StatusItem::Tracked { unstaged: '.', .. } => {}
                StatusItem::Tracked {
                    staged,
                    unstaged,
                    path,
                    orig_path,
                } => items.push(StatusItem::Tracked {
                    staged: '.',
                    unstaged: *unstaged,
                    path: path.clone(),
                    orig_path: orig_path.clone().filter(|_| !matches!(staged, 'R' | 'C')),
                }),
            }
        }
        Some(Self {
            branch_oid: self.branch_oid,
            branch_head: self.branch_head.clone(),
            upstream: self.upstream.clone(),
            upstream_counts: self.upstream_counts,
            gitlinks: self
                .gitlinks
                .iter()
                .filter(|gitlink| items.iter().any(|item| item.path() == gitlink.as_str()))
                .cloned()
                .collect(),
            items,
            staged_print: nothing_staged(),
        })
    }
}

/// [`WorktreeStatus::staged_print`] of an index that holds what HEAD does:
/// the hash [`parse_status`] ends on where no entry is staged.
fn nothing_staged() -> u64 {
    std::hash::Hasher::finish(&std::collections::hash_map::DefaultHasher::new())
}

/// How many entries fall into each bucket, counted in one pass: the
/// pane reads four and `hard_reset_takes` the fifth, and `-uall` makes
/// the list as long as the tree is dirty.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub staged: usize,
    pub unstaged: usize,
    pub untracked: usize,
    pub conflicted: usize,
    /// Split across index and working tree; also counted in both `staged`
    /// and `unstaged`.
    pub partially_staged: usize,
}

impl Counts {
    pub fn of(status: &WorktreeStatus) -> Self {
        let mut counts = Self::default();
        for item in &status.items {
            match item {
                StatusItem::Tracked {
                    staged, unstaged, ..
                } => {
                    counts.staged += usize::from(*staged != '.');
                    counts.unstaged += usize::from(*unstaged != '.');
                    counts.partially_staged += usize::from(*staged != '.' && *unstaged != '.');
                }
                StatusItem::Unmerged { .. } => counts.conflicted += 1,
                StatusItem::Untracked { .. } => counts.untracked += 1,
            }
        }
        counts
    }

    /// How many files a `reset --hard` takes with it: each changed tracked
    /// path once, whichever sides changed, plus the unmerged ones.
    /// Untracked files survive; a staged addition does not (it is in the
    /// index, so the reset removes it).
    pub fn hard_reset_takes(&self) -> usize {
        (self.staged + self.unstaged).saturating_sub(self.partially_staged) + self.conflicted
    }
}

/// How many rows of each change kind a worktree list holds, counted
/// the way that list is built so the tally and the list agree:
/// [`Kinds::of`] for this window's pane, which lists a path once per side
/// it changed on, and [`Kinds::folded`] for another worktree's pane, which
/// cannot move that index and lists one row per path. The kinds are the
/// file rows' letters (`models::nav` builds a row per side; `ChangeIcon`
/// reads the letter). Files, not lines: a `+N -M` count would cost one
/// more `git diff --numstat HEAD` per read. Counted per row, not per
/// path, or the row's numbers and the list's length disagree.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Kinds {
    pub added: usize,
    pub modified: usize,
    pub deleted: usize,
    pub renamed: usize,
    pub copied: usize,
    pub conflicted: usize,
}

impl Kinds {
    pub fn of(status: &WorktreeStatus) -> Self {
        let mut kinds = Self::default();
        for item in &status.items {
            match item {
                // One row whatever the stage letters say: the pane lists
                // conflicts in their own bucket.
                StatusItem::Unmerged { .. } => kinds.conflicted += 1,
                // Nothing of it is in the index: the whole file is to be
                // added.
                StatusItem::Untracked { .. } => kinds.added += 1,
                StatusItem::Tracked {
                    staged, unstaged, ..
                } => {
                    kinds.take(*staged);
                    kinds.take(*unstaged);
                }
            }
        }
        kinds
    }

    /// The same six counted once per path, for another worktree's pane
    /// ([`Kinds`]).
    pub fn folded(status: &WorktreeStatus) -> Self {
        let mut kinds = Self::default();
        for item in &status.items {
            match item {
                StatusItem::Unmerged { .. } => kinds.conflicted += 1,
                StatusItem::Untracked { .. } => kinds.added += 1,
                // The index's letter wins: added then edited is still an
                // addition against HEAD.
                StatusItem::Tracked {
                    staged, unstaged, ..
                } => kinds.take(match *staged == '.' {
                    true => *unstaged,
                    false => *staged,
                }),
            }
        }
        kinds
    }

    /// One side's letter. `.` has no row; `T` is an edit (the same path
    /// holding something else).
    fn take(&mut self, code: char) {
        match code {
            '.' => {}
            'A' => self.added += 1,
            'D' => self.deleted += 1,
            'R' => self.renamed += 1,
            'C' => self.copied += 1,
            _ => self.modified += 1,
        }
    }

    #[cfg(test)]
    pub fn total(&self) -> usize {
        self.added + self.modified + self.deleted + self.renamed + self.copied + self.conflicted
    }
}

/// Fatal parse error (the stream shape is fixed; a mismatch means the
/// snapshot cannot be trusted).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("malformed status --porcelain=v2 entry: {0}")]
pub struct StatusParseError(pub String);

/// Parses `git status --porcelain=v2 -z --branch` output.
pub fn parse_status(bytes: &[u8]) -> Result<WorktreeStatus, StatusParseError> {
    use std::hash::{Hash, Hasher};
    let mut status = WorktreeStatus::default();
    let mut staged_print = std::collections::hash_map::DefaultHasher::new();
    let mut tokens = bytes
        .split(|b| *b == 0)
        .filter(|t| !t.is_empty())
        .map(String::from_utf8_lossy);

    while let Some(token) = tokens.next() {
        if let Some(header) = token.strip_prefix("# ") {
            parse_header(header, &mut status);
            continue;
        }
        let mut kind_split = token.splitn(2, ' ');
        let kind = kind_split.next().unwrap_or_default();
        let rest = kind_split.next().unwrap_or_default();
        match kind {
            // `1 XY sub mH mI mW hH hI path`: 6 fields between XY and path.
            "1" => {
                let (xy, gitlink, path) = split_fields(rest, 6, &token)?;
                if xy.0 != '.' {
                    token.hash(&mut staged_print);
                }
                if gitlink {
                    status.gitlinks.push(path.clone());
                }
                status.items.push(StatusItem::Tracked {
                    staged: xy.0,
                    unstaged: xy.1,
                    path,
                    orig_path: None,
                });
            }
            // `2 XY sub mH mI mW hH hI Xscore path` + NUL + origPath.
            "2" => {
                let (xy, gitlink, path) = split_fields(rest, 7, &token)?;
                let orig = tokens
                    .next()
                    .ok_or_else(|| StatusParseError(token.to_string()))?;
                if xy.0 != '.' {
                    (&token, &orig).hash(&mut staged_print);
                }
                if gitlink {
                    status.gitlinks.push(path.clone());
                }
                status.items.push(StatusItem::Tracked {
                    staged: xy.0,
                    unstaged: xy.1,
                    path,
                    orig_path: Some(orig.into_owned()),
                });
            }
            // `u XY sub m1 m2 m3 mW h1 h2 h3 path`: 8 between XY and path.
            "u" => {
                let (xy, gitlink, path) = split_fields(rest, 8, &token)?;
                if gitlink {
                    status.gitlinks.push(path.clone());
                }
                status.items.push(StatusItem::Unmerged {
                    ours: xy.0,
                    theirs: xy.1,
                    path,
                });
            }
            "?" => status.items.push(StatusItem::Untracked {
                path: rest.to_string(),
            }),
            // Only `--ignored` emits `!`; skipped so a caller passing it
            // still parses.
            "!" => {}
            _ => return Err(StatusParseError(token.to_string())),
        }
    }
    status.staged_print = staged_print.finish();
    Ok(status)
}

/// Splits `<XY> <sub> <field...> <path>` — `n` fields between XY and the
/// path, the first of them `<sub>` —: XY, whether `<sub>` names a gitlink
/// (`S…`, `N...` for anything else), and the path (which may itself
/// contain spaces).
fn split_fields(
    rest: &str,
    skipped: usize,
    context: &str,
) -> Result<((char, char), bool, String), StatusParseError> {
    let mut parts = rest.splitn(skipped + 2, ' ');
    let xy = parts
        .next()
        .ok_or_else(|| StatusParseError(context.into()))?;
    let mut chars = xy.chars();
    let (Some(x), Some(y), None) = (chars.next(), chars.next(), chars.next()) else {
        return Err(StatusParseError(context.into()));
    };
    let mut gitlink = false;
    for at in 0..skipped {
        let field = parts
            .next()
            .ok_or_else(|| StatusParseError(context.into()))?;
        if at == 0 {
            gitlink = field.starts_with('S');
        }
    }
    let path = parts
        .next()
        .ok_or_else(|| StatusParseError(context.into()))?;
    Ok(((x, y), gitlink, path.to_string()))
}

fn parse_header(header: &str, status: &mut WorktreeStatus) {
    let Some((key, value)) = header.split_once(' ') else {
        return;
    };
    match key {
        "branch.oid" => {
            status.branch_oid = Oid::from_hex(value.trim().as_bytes()).ok();
        }
        "branch.head" => {
            let v = value.trim();
            status.branch_head = (v != "(detached)").then(|| v.to_string());
        }
        "branch.upstream" => status.upstream = Some(value.trim().to_string()),
        "branch.ab" => {
            let mut counts = crate::AheadBehind::default();
            for part in value.split_whitespace() {
                if let Some(n) = part.strip_prefix('+') {
                    counts.ahead = n.parse().unwrap_or(0);
                } else if let Some(n) = part.strip_prefix('-') {
                    counts.behind = n.parse().unwrap_or(0);
                }
            }
            status.upstream_counts = Some(counts);
        }
        _ => {}
    }
}

pub async fn load(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<WorktreeStatus, GitError> {
    // `-uall` pins the untracked listing against user config and lists a
    // new directory's files; `-unormal` would give one `dir/` entry with no
    // per-file diff to stage from. A repository inside the working tree
    // still stays one `vendor/nest/` entry: a path ending in `/` here is a
    // directory git did not open, the one place a reader cutting on `/`
    // meets an empty last segment, so it is drawn as one row for the
    // directory itself (the app's `models::pathtree` keeps the `/` in the
    // name). Its diff is empty: `diff --no-index -- /dev/null <dir>` makes
    // no patch (exit 1 and words on stderr, which `answers_by_code(1)`
    // takes — `details::file_diff_raw`). Held by `status_integration`.
    load_listing(executor, workdir, "-uall", cancel).await
}

/// [`load`] without the untracked files, for a write that asks only after
/// tracked paths: the walk for untracked files is a big tree's larger
/// part of a status.
pub async fn load_tracked(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<WorktreeStatus, GitError> {
    load_listing(executor, workdir, "-uno", cancel).await
}

async fn load_listing(
    executor: &GitExecutor,
    workdir: &Path,
    untracked: &str,
    cancel: &CancellationToken,
) -> Result<WorktreeStatus, GitError> {
    let cmd = GitCommand::new().cwd(workdir).args([
        "status",
        "--porcelain=v2",
        "-z",
        "--branch",
        untracked,
    ]);
    let out = executor.run(cmd, cancel).await?;
    parse_status(&out.stdout).map_err(|e| GitError::UnexpectedOutput {
        command: "git status --porcelain=v2 -z --branch".to_string(),
        message: e.to_string(),
    })
}

#[cfg(test)]
mod tests;
