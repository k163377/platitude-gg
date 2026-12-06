//! Refs listing (`for-each-ref`) and HEAD state.
//!
//! Records are newline-separated (refnames cannot contain newlines), fields
//! NUL-separated via `%00`.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::oid::Oid;
use crate::process::{GitCommand, GitExecutor};

/// `--format=` for `for-each-ref`; keep in sync with [`parse_refs`].
///
/// Ahead / behind ride the listing (`%(upstream:track)`, read by
/// `parse_track`): no process of their own. What they cost scales with the
/// branches that have an upstream and stand apart from it — git does not
/// walk an upstream on the same commit, so a level branch and a ref with
/// no upstream (tags, remote-tracking) pay nothing — and the commit-graph
/// keeps a deep divergence cheap.
///
/// What a branch tracks rides it too (`%(upstream:remotename)`,
/// `%(upstream:remoteref)`: `branch.<n>.remote` and `.merge` as written,
/// `.` and a merge outside `refs/heads/` among them) — read with the
/// upstream the row draws, so a row's push is decided off the same reading
/// (`RefsSnapshot::branch_push_spec`, `RefsSnapshot::upstream_keys`).
/// Only where git names an upstream (`%(upstream)`), gone or not (git
/// 2.55): keys it cannot follow to one — a remote with no configuration,
/// one key alone, a merge no fetch refspec takes in — come empty, as for a
/// branch that tracks nothing.
pub const REFS_FORMAT_ARG: &str = "--format=%(refname)%00%(objecttype)%00%(objectname)%00%(*objectname)%00%(upstream)%00%(HEAD)%00%(creatordate:unix)%00%(upstream:track)%00%(upstream:remotename)%00%(upstream:remoteref)";

const REFS_FIELDS: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefNamespace {
    LocalBranch,
    RemoteBranch,
    Tag,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefEntry {
    /// Full refname (`refs/heads/main`).
    pub name: crate::Name,
    /// Display name (`main`, `origin/main`, `v1.0`).
    pub short: crate::Name,
    pub kind: RefNamespace,
    /// Direct target of the ref (a tag object for annotated tags).
    pub target: Oid,
    /// Peeled commit for annotated tags.
    pub peeled: Option<Oid>,
    /// Configured upstream refname (`refs/remotes/origin/main`), if any.
    /// May point at a deleted remote branch; see
    /// [`RemoteBranches::has_counterpart`].
    pub upstream: Option<crate::Name>,
    /// True for the branch HEAD is on (never true when detached).
    pub is_head: bool,
    /// Creator date (unix seconds); tag date for annotated tags, commit
    /// date otherwise.
    pub created_unix: i64,
    /// Commits ahead of / behind the upstream as of the last fetch. Both
    /// zero when level, with no upstream, or with the remote ref gone —
    /// tell those apart by `upstream` and
    /// [`RemoteBranches::has_counterpart`]: the listing's rows are joined
    /// to their upstream by name afterwards, and whether these counts speak
    /// is decided there (`RefsSnapshot::branch_push`).
    pub counts: crate::AheadBehind,
    /// `branch.<n>.remote` for a local branch (`.` for this repository);
    /// `None` where git names no upstream off the keys ([`REFS_FORMAT_ARG`]),
    /// and for every other ref.
    pub tracks: Option<crate::Name>,
    /// `branch.<n>.merge`, the branch it tracks there by its full name;
    /// `None` as `tracks` is.
    pub merge: Option<crate::Name>,
}

impl RefEntry {
    /// The commit this ref designates (annotated tags peeled).
    pub fn commit_oid(&self) -> Oid {
        self.peeled.unwrap_or(self.target)
    }

    /// The configured upstream is a branch here, there or gone: git names
    /// it by its own full name, where a remote branch's goes through the
    /// fetch refspec (`refs/remotes/…`) — as does a remote-tracking ref set
    /// by hand under `branch.<n>.remote = .`, which the row draws as the
    /// remote branch it is. Told by that name only — a branch here may be
    /// called `origin/main`. Where the push goes is the key's
    /// ([`Self::tracks_here`]).
    pub fn upstream_is_here(&self) -> bool {
        self.upstream
            .as_deref()
            .is_some_and(|up| up.starts_with("refs/heads/"))
    }

    /// `branch.<n>.remote` is this repository (`.`): a push by the keys
    /// stays here (`remote::push_spec`), whatever the upstream is named —
    /// a branch here, or a remote-tracking ref set by hand.
    pub fn tracks_here(&self) -> bool {
        self.tracks.as_deref() == Some(crate::remote::THIS_REPOSITORY)
    }

    /// The upstream is a branch under this one's own name there
    /// (`branch.<n>.merge` = `refs/heads/<n>`): of the branches naming one
    /// upstream, the one it belongs to ([`RemoteBranches`]).
    pub fn tracks_own_name(&self) -> bool {
        self.merge
            .as_deref()
            .and_then(|merge| merge.strip_prefix("refs/heads/"))
            == Some(self.short.as_str())
    }
}

/// Non-fatal: a malformed entry is skipped with a warning, the rest kept.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("malformed for-each-ref line: {0}")]
pub struct RefsParseError(pub String);

/// Parses `for-each-ref` output produced with [`REFS_FORMAT_ARG`].
///
/// Skips `refs/remotes/<remote>/HEAD` symrefs (UI noise) and refs outside
/// the three queried namespaces.
pub fn parse_refs(bytes: &[u8]) -> Vec<RefEntry> {
    let mut out = Vec::new();
    for line in bytes.split(|b| *b == b'\n') {
        if line.is_empty() {
            continue;
        }
        match parse_line(line) {
            Ok(Some(entry)) => out.push(entry),
            Ok(None) => {}
            Err(e) => tracing::warn!(error = %e, "skipping unparsable ref"),
        }
    }
    out
}

fn parse_line(line: &[u8]) -> Result<Option<RefEntry>, RefsParseError> {
    let lossy = || String::from_utf8_lossy(line).into_owned();
    let mut tokens = line.split(|b| *b == 0);
    let mut fields = [&[][..]; REFS_FIELDS];
    for field in &mut fields {
        *field = tokens.next().ok_or_else(|| RefsParseError(lossy()))?;
    }
    if tokens.next().is_some() {
        return Err(RefsParseError(lossy()));
    }
    let name: crate::Name = String::from_utf8_lossy(fields[0]).into_owned().into();

    let (kind, short) = if let Some(rest) = name.strip_prefix("refs/heads/") {
        (RefNamespace::LocalBranch, crate::Name::from(rest))
    } else if let Some(rest) = name.strip_prefix("refs/remotes/") {
        if rest.ends_with("/HEAD") {
            return Ok(None);
        }
        (RefNamespace::RemoteBranch, crate::Name::from(rest))
    } else if let Some(rest) = name.strip_prefix("refs/tags/") {
        (RefNamespace::Tag, crate::Name::from(rest))
    } else {
        return Ok(None);
    };

    let target = Oid::from_hex(fields[2]).map_err(|_| RefsParseError(lossy()))?;
    let peeled = if fields[3].is_empty() {
        None
    } else {
        Some(Oid::from_hex(fields[3]).map_err(|_| RefsParseError(lossy()))?)
    };
    let upstream = if fields[4].is_empty() {
        None
    } else {
        Some(String::from_utf8_lossy(fields[4]).into_owned().into())
    };
    let is_head = fields[5] == b"*";
    let created_unix = std::str::from_utf8(fields[6])
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0);
    let counts = parse_track(fields[7]);
    let text = |field: &[u8]| {
        (!field.is_empty()).then(|| crate::Name::from(String::from_utf8_lossy(field).as_ref()))
    };
    let (tracks, merge) = (text(fields[8]), text(fields[9]));

    Ok(Some(RefEntry {
        name,
        short,
        kind,
        target,
        peeled,
        upstream,
        is_head,
        created_unix,
        counts,
        tracks,
        merge,
    }))
}

/// Reads `%(upstream:track)` (and `%(push:track)`, the same words):
/// `[ahead 2]`, `[behind 1]`, `[ahead 1, behind 1]`, `[gone]`, or empty
/// when level; git omits a zero leg (2.55). Parsing the words is safe only because
/// `for-each-ref` is plumbing and never localizes them: ref-filter's
/// `ref_msg` stays untranslated unless a porcelain calls
/// `setup_ref_filter_porcelain_msg()`, so the same shape out of
/// `git branch -vv` cannot be parsed.
///
/// `[gone]` and level both read 0/0: telling them apart is `upstream`'s and
/// `RemoteBranches::has_counterpart`'s
/// (`refs_integration::a_branch_counts_how_far_it_stands_from_its_upstream`).
pub(crate) fn parse_track(field: &[u8]) -> crate::AheadBehind {
    let mut counts = crate::AheadBehind::default();
    let Some(inside) = field
        .strip_prefix(b"[")
        .and_then(|rest| rest.strip_suffix(b"]"))
    else {
        return counts;
    };
    for leg in inside.split(|b| *b == b',') {
        let leg = std::str::from_utf8(leg).unwrap_or_default().trim();
        if let Some(count) = leg.strip_prefix("ahead ") {
            counts.ahead = count.parse().unwrap_or(0);
        } else if let Some(count) = leg.strip_prefix("behind ") {
            counts.behind = count.parse().unwrap_or(0);
        }
    }
    counts
}

/// The remote branches, by the refname an upstream names, and the local
/// branches naming each upstream.
///
/// Built once per listing: the question is asked once per local branch,
/// and scanning the listing instead makes the join a product of the two.
pub struct RemoteBranches<'a> {
    by_refname: HashMap<&'a str, &'a RefEntry>,
    /// The other direction of the upstream setting, by the upstream's
    /// refname.
    trackers: HashMap<&'a str, Trackers<'a>>,
}

/// The local branches tracking one upstream. `switch -c topic origin/main`
/// and `worktree add -b` make `origin/main` the upstream of every branch
/// started from it, so one upstream can have many.
struct Trackers<'a> {
    count: usize,
    /// The one the upstream's row carries ([`RemoteBranches::tracked_by`]).
    carried: &'a RefEntry,
}

impl<'a> RemoteBranches<'a> {
    pub fn index(refs: &'a [RefEntry]) -> Self {
        let by_refname = refs
            .iter()
            .filter(|r| r.kind == RefNamespace::RemoteBranch)
            .map(|r| (r.name.as_str(), r))
            .collect();
        let mut trackers: HashMap<&'a str, Trackers<'a>> = HashMap::new();
        for local in refs.iter().filter(|r| r.kind == RefNamespace::LocalBranch) {
            let Some(up) = local.upstream.as_deref() else {
                continue;
            };
            let entry = trackers.entry(up).or_insert(Trackers {
                count: 0,
                carried: local,
            });
            entry.count += 1;
            if local.tracks_own_name() && !entry.carried.tracks_own_name() {
                entry.carried = local;
            }
        }
        Self {
            by_refname,
            trackers,
        }
    }

    /// The remote branch a local one speaks for, wherever the two stand:
    /// its configured upstream only (user decision — ask before changing).
    /// A same-named remote branch is a different branch, as git reads it
    /// (デザイン規約 §グラフ行のダブルクリック): git reads only
    /// `branch.<name>.merge`, which `refs_integration` holds by asking real
    /// git for `%(upstream)`. No index by branch name either: built, it
    /// would walk every remote branch on every read of the refs.
    pub fn spoken_for(&self, local: &RefEntry) -> Option<&'a RefEntry> {
        let up = local.upstream.as_deref()?;
        self.by_refname.get(up).copied()
    }

    /// Whether the configured upstream still exists; anything else, a
    /// pruned upstream included, is "local only".
    pub fn has_counterpart(&self, local: &RefEntry) -> bool {
        self.spoken_for(local).is_some()
    }

    /// The remote this branch speaks for when both stand on the same
    /// commit: what the graph's cloud on the branch's chip says, "its
    /// remote is on this row" (デザイン規約 §グラフ行のダブルクリック). The
    /// graph wears the cloud only where the two agree (user decision — ask
    /// before changing); the sidebar asks `spoken_for`, whether there is a
    /// counterpart at all. Which remote's reading it is, only the hover card
    /// says.
    pub fn level_counterpart(&self, local: &RefEntry) -> Option<&'a RefEntry> {
        self.spoken_for(local)
            .filter(|remote| remote.commit_oid() == local.commit_oid())
    }

    /// The [`Self::level_counterpart`] folded into the branch's chip
    /// (デザイン規約 §グラフ行のダブルクリック): `origin/main` beside `main`
    /// says again what the cloud said; never when the two stand apart, so
    /// no split hides. Every fold wears the cloud, so no remote is folded
    /// away by a chip that then says nothing about it.
    ///
    /// An upstream several branches name folds only into the one carrying
    /// its name; named by one branch alone, it folds whatever the name
    /// (user decision — ask before changing). Folded into a branch started
    /// from it, the remote's name would leave the graph while the branch
    /// carrying it stands elsewhere. Unfolded, it is a chip of its own on
    /// the row, and every branch level with it still wears the cloud.
    pub fn folded_counterpart(&self, local: &RefEntry) -> Option<&'a RefEntry> {
        let up = local.upstream.as_deref()?;
        let alone = self.trackers.get(up).is_some_and(|t| t.count == 1);
        if !alone && !local.tracks_own_name() {
            return None;
        }
        self.level_counterpart(local)
    }

    /// The local branch measured against this remote-tracking ref, the far
    /// side of [`Self::spoken_for`], whose counts the ref's row carries. A
    /// row carries one name, and several branches can track one ref: the
    /// one carrying its name ([`RefEntry::tracks_own_name`]), else the first
    /// in refname order, which keeps the pick stable.
    pub fn tracked_by(&self, reading: &RefEntry) -> Option<&'a RefEntry> {
        self.trackers.get(reading.name.as_str()).map(|t| t.carried)
    }

    /// Remote branches folded into a local branch's chip
    /// ([`Self::folded_counterpart`]).
    pub fn folded_into_local(&self, refs: &'a [RefEntry]) -> HashSet<&'a str> {
        refs.iter()
            .filter(|r| r.kind == RefNamespace::LocalBranch)
            .filter_map(|local| self.folded_counterpart(local))
            .map(|remote| remote.name.as_str())
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadState {
    /// Current branch short name; `None` when detached or unborn.
    pub branch: Option<String>,
    /// Commit HEAD resolves to; `None` for an unborn branch (empty repo).
    pub oid: Option<Oid>,
    pub detached: bool,
    /// While HEAD is on no branch, the one a rebase or bisect standing here
    /// keeps to the worktree, and which of them keeps it
    /// (`worktrees::kept_at`) — the branch git itself still counts as this
    /// worktree's. `None` on a branch, and where no operation holds one.
    /// Filled by the session ([`Self::with_kept_at`]). Part of the record's
    /// equality, so a record whose only change is this one counts as moved:
    /// `rebase --quit` leaves HEAD where it was and takes the branch away.
    pub kept: Option<crate::worktrees::KeptBranch>,
}

impl HeadState {
    /// From a read's branch and commit; detached is a commit with no
    /// branch. The constructor for the reads compared in one record
    /// (`session::standing`), but for [`head_in`]'s attached HEAD. Holds
    /// nothing until [`Self::with_kept_at`] reads it.
    pub fn of(branch: Option<String>, oid: Option<Oid>) -> Self {
        Self {
            detached: branch.is_none() && oid.is_some(),
            branch,
            oid,
            kept: None,
        }
    }

    /// With [`Self::kept`] read off the worktree's own git directory —
    /// plain file reads, and only while detached.
    #[must_use]
    pub fn with_kept_at(mut self, git_dir: &Path) -> Self {
        self.kept = if self.detached {
            crate::worktrees::kept_at(git_dir)
        } else {
            None
        };
        self
    }
}

/// Reads HEAD out of a listing, sparing [`head_state`]'s two processes.
/// `None` (detached or unborn: no ref is marked) means ask git.
pub fn head_in(refs: &[RefEntry]) -> Option<HeadState> {
    let on = refs.iter().find(|r| r.is_head)?;
    Some(HeadState {
        branch: Some(on.short.to_string()),
        oid: Some(on.commit_oid()),
        detached: false,
        kept: None,
    })
}

pub async fn load(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Vec<RefEntry>, GitError> {
    let cmd = GitCommand::new().cwd(workdir).args([
        "for-each-ref",
        REFS_FORMAT_ARG,
        "refs/heads",
        "refs/remotes",
        "refs/tags",
    ]);
    let out = executor.run(cmd, cancel).await?;
    Ok(parse_refs(&out.stdout))
}

/// Just the commits the remote-tracking branches stand on.
///
/// A listing of its own because the graph pass asks it before the refs
/// read has landed, and the narrow listing stays cheap where the whole
/// one is not.
pub async fn remote_tips(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Vec<Oid>, GitError> {
    let cmd = GitCommand::new().cwd(workdir).args([
        "for-each-ref",
        "--format=%(objectname)",
        "refs/remotes",
    ]);
    let out = executor.run(cmd, cancel).await?;
    Ok(out
        .stdout_utf8()
        .lines()
        .filter_map(|line| Oid::from_hex_str(line.trim()).ok())
        .collect())
}

/// Just the commit HEAD stands on: [`head_state`] without the branch, in
/// one process for the walk before any refs read has landed
/// (`session::walk`) — on Windows the launch is most of a read's cost
/// (ci/baseline/code-costs-windows-x64.md §git のプロセス代).
///
/// `None` is an unborn HEAD.
pub async fn head_tip(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Option<Oid>, GitError> {
    let head = executor
        .run_unchecked(
            GitCommand::new()
                .cwd(workdir)
                // Exit 1: HEAD is unborn.
                .answers_by_code(1)
                .args(["rev-parse", "--verify", "-q", "HEAD"]),
            cancel,
        )
        .await?;
    if head.code != 0 {
        return Ok(None);
    }
    Oid::from_hex(head.stdout_utf8().trim().as_bytes())
        .map(Some)
        .map_err(|_| GitError::UnexpectedOutput {
            command: "git rev-parse --verify -q HEAD".to_string(),
            message: head.stdout_utf8().trim().to_string(),
        })
}

/// Where HEAD is: the branch it is on, if any, and its commit. The two
/// reads run concurrently; neither feeds the other.
pub async fn head_state(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<HeadState, GitError> {
    // Full name, cut here: with a same-named tag `--short` answers
    // `heads/x` while status says `x`, and the record would see two HEADs.
    let symbolic = executor.run_unchecked(
        GitCommand::new()
            .cwd(workdir)
            // Exit 1: HEAD is detached.
            .answers_by_code(1)
            .args(["symbolic-ref", "-q", "HEAD"]),
        cancel,
    );
    let (sym, oid) = tokio::join!(symbolic, head_tip(executor, workdir, cancel));
    let sym = sym?;
    let branch = (sym.code == 0).then(|| {
        let full = sym.stdout_utf8().trim().to_string();
        full.trim_prefix("refs/heads/").to_string()
    });

    Ok(HeadState::of(branch, oid?))
}

/// Splits a remote-tracking display name (`origin/main`) into the remote
/// and the branch on it, against the configured remote names. A remote's
/// own name may contain `/`, so the cut is the longest configured name
/// the ref starts with.
pub fn split_remote_ref<'a>(
    full: &'a str,
    remotes: impl IntoIterator<Item = &'a str>,
) -> Option<(&'a str, &'a str)> {
    let mut best: Option<&'a str> = None;
    for name in remotes {
        if name.is_empty() || name.len() <= best.map_or(0, str::len) {
            continue;
        }
        let cut = full.strip_prefix(name);
        if cut.is_some_and(|rest| rest.starts_with('/')) {
            best = Some(name);
        }
    }
    best.map(|name| (name, &full[name.len() + 1..]))
}

/// [`split_remote_ref`], falling back to the first slash when no
/// configured remote owns the ref (list still loading, or refs left
/// without a remote). Acting on the fallback lets git answer loudly;
/// refusing to split would make the press a silent no-op.
pub fn split_remote_ref_or_first_slash<'a>(
    full: &'a str,
    remotes: impl IntoIterator<Item = &'a str>,
) -> Option<(&'a str, &'a str)> {
    split_remote_ref(full, remotes).or_else(|| full.split_once('/'))
}

#[cfg(test)]
mod tests;
