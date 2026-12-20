//! The reading as a whole: the reflogs — every one in a single walk, begun
//! once the worktrees are listed — beside the record, the names taken and
//! the stash list; then one walk of what they and the record name that no
//! ref reaches; then which tips are here beside which worktree each copy
//! goes back into. Each step is one git however much it is asked about
//! (`lost::listed`), and no step waits for one it does not read. The read
//! of the newest part alone (`read_since`) takes the same steps with the
//! reflogs' newest lines for the first (`recent_reflogs`).

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::task::Poll;

use tokio_util::sync::CancellationToken;

use super::entries::{Here, Settled, Taken, entries};
use super::lost::{Walked, unreached};
use super::moves::{Line, Move, branch_moves, head_moves, parse_lines};
use super::records;
use super::{Discard, Look, Restore};
use crate::error::GitError;
use crate::oid::Oid;
use crate::process::{GitCommand, GitExecutor};
use crate::worktrees::WorktreeEntry;

/// A worktree whose HEAD reflog is read.
struct Worktree {
    /// [`super::MAIN_WORKTREE`], or its name under `$GIT_DIR/worktrees/` — what
    /// the record's `Worktree:` names it by — and where it stands now.
    id: String,
    path: String,
    /// The ref that names its HEAD from the worktree the session stands in.
    head: String,
    /// The branch it has out; `None` while detached.
    on: Option<String>,
    folder: String,
    /// How an entry names it: empty for the worktree the session stands in.
    label: String,
    /// The commit a detached HEAD holds, which no branch may.
    detached_at: Option<Oid>,
}

/// What destructive operations took away in the repository `workdir`
/// stands in, newest first: every move off a tip that left commits no ref
/// reaches, read off each reflog's newest `limit` lines (the graph's
/// window, following its growth and the configured first count; `None`
/// reads them whole), and the record's lines to the same depth — each with
/// the parts a restore brings back (`entries`). Read in the background,
/// never on a UI action's path (性能.md §設計規則).
pub async fn read_repo(
    executor: &GitExecutor,
    workdir: &Path,
    limit: Option<usize>,
    cancel: &CancellationToken,
) -> Result<Vec<Discard>, GitError> {
    read(executor, workdir, limit, None, cancel).await
}

/// What [`read_repo`] finds taken away at or after `since` (epoch
/// seconds), and no more: the list's newest part, read before the whole so
/// it need not wait for it. Its cost goes by the lines since then — of the
/// reflogs only the newest lines are walked (`recent_reflogs`), and the
/// walk of what no ref reaches starts from their tips alone — where the
/// whole read's goes by everything the reflogs hold (the record:
/// code-costs).
///
/// The same entries as the whole read's of that time, but where telling an
/// entry takes a line from before `since`:
/// - an operation the moment falls inside — its reflog line before `since`,
///   the record's line of it after (the record is written once the write
///   has answered): the work a `reset --hard` threw away is listed without
///   the commits it took, and the branches one rebase moved are not listed;
/// - a move the whole read holds to be an older branch move's (`settle`: a
///   detached HEAD left on the tip a reset before `since` took the branch
///   off) is listed by itself;
/// - a reflog whose lines are not in order of time (`recent_reflogs`).
///
/// The whole read lists each as it is.
pub async fn read_since(
    executor: &GitExecutor,
    workdir: &Path,
    limit: Option<usize>,
    since: i64,
    cancel: &CancellationToken,
) -> Result<Vec<Discard>, GitError> {
    read(executor, workdir, limit, Some(since), cancel).await
}

async fn read(
    executor: &GitExecutor,
    workdir: &Path,
    limit: Option<usize>,
    since: Option<i64>,
    cancel: &CancellationToken,
) -> Result<Vec<Discard>, GitError> {
    let logs = async {
        let listed = crate::worktrees::load(executor, workdir, cancel).await?;
        let worktrees = worktrees_of(listed, workdir).await?;
        let reflogs = match since {
            Some(since) => recent_reflogs(executor, workdir, &worktrees, since, cancel).await?,
            None => reflogs(executor, workdir, &worktrees, cancel).await?,
        };
        Ok::<_, GitError>((worktrees, reflogs))
    };
    let ((worktrees, mut reflogs), recorded, taken, stashed) = tokio::try_join!(
        logs,
        records::read(executor, workdir, limit, since, cancel),
        taken_names(executor, workdir, cancel),
        stash_entries(executor, workdir, cancel),
    )?;
    if let Some(limit) = limit {
        reflogs.values_mut().for_each(|lines| lines.truncate(limit));
    }
    let mut by_head = Vec::new();
    for worktree in &worktrees {
        if let Some(lines) = reflogs.remove(&worktree.head) {
            by_head.extend(head_moves(
                &worktree.folder,
                &worktree.label,
                if worktree.label.is_empty() {
                    ""
                } else {
                    &worktree.path
                },
                worktree.on.as_deref(),
                &lines,
            ));
        }
    }
    // What is left is the branches'.
    let by_branch: Vec<Move> = reflogs
        .iter()
        .flat_map(|(branch, lines)| branch_moves(branch, lines))
        .collect();
    let mut named = HashSet::new();
    let starts: Vec<Oid> = by_branch
        .iter()
        .chain(&by_head)
        .flat_map(|found| [found.old, found.new])
        .chain(recorded.lines.iter().flat_map(record_tips))
        .filter(|oid| named.insert(*oid))
        .collect();
    // Every stash entry holds what it stood on, not only the newest one
    // `refs/stash` names.
    let held: Vec<Oid> = worktrees
        .iter()
        .filter_map(|worktree| worktree.detached_at)
        .chain(stashed)
        .collect();
    let walked = unreached(executor, workdir, &starts, &held, cancel).await?;
    let settled = settle(by_branch, by_head, &walked);
    let mut found = entries_of(settled, recorded, worktrees, walked, taken, workdir).await?;
    let (present, git_dirs) = tokio::try_join!(
        present_tips(executor, workdir, &found, cancel),
        worktree_git_dirs(executor, &found, cancel),
    )?;
    for part in found.iter_mut().flat_map(|entry| entry.parts.iter_mut()) {
        if part.look != Look::Uncommitted && !present.contains(&part.tip) {
            part.look = Look::Absent;
        }
        if let Restore::Changes { path, git_dir, .. } = &mut part.restore
            && let Some(named) = git_dirs.get(path.as_str())
        {
            git_dir.clone_from(named);
        }
    }
    found.sort_by_key(|d| Reverse(d.at));
    Ok(found)
}

/// What `look` makes of git's answer to `command`, on a blocking thread: it
/// looks on the disk for worktrees the session does not stand in, any of
/// which can be on a server that is not answering
/// ([`crate::repo::folder_stands`]). git's answer is no sign that one is
/// within reach: a locked worktree — git-worktree(1)'s advice for one on a
/// share — is listed without a look at its folder
/// (`git_lists_a_locked_worktree_whose_folder_is_gone`), and the record
/// names worktrees long gone.
async fn looked_up<T: Send + 'static>(
    command: &str,
    look: impl FnOnce() -> T + Send + 'static,
) -> Result<T, GitError> {
    tokio::task::spawn_blocking(look)
        .await
        .map_err(|e| GitError::UnexpectedOutput {
            command: command.to_string(),
            message: e.to_string(),
        })
}

/// Every entry ([`entries`]), each worktree it names looked up on the disk.
async fn entries_of(
    settled: Vec<Settled>,
    recorded: records::Read,
    worktrees: Vec<Worktree>,
    walked: Walked,
    taken: Taken,
    workdir: &Path,
) -> Result<Vec<Discard>, GitError> {
    let workdir = workdir.to_path_buf();
    looked_up("git log --walk-reflogs", move || {
        let here = Here {
            workdir: std::fs::canonicalize(&workdir).ok(),
            worktrees: worktrees
                .into_iter()
                .map(|worktree| (worktree.id, worktree.path))
                .collect(),
            walked: &walked,
            taken: &taken,
            restored: &recorded.restored_parts,
        };
        entries(settled, &recorded.lines, &here)
    })
    .await
}

/// The git directory of each worktree a part puts work back into, by the
/// worktree's path, as a session opened there names it
/// ([`super::restore::worktree_at`]): the key of that worktree's write
/// order, which the restore takes its turn in
/// (`session::writes::Orders::Into`). Asked once per worktree; a worktree
/// gone — a folder left where it stood included — is named by nothing.
async fn worktree_git_dirs(
    executor: &GitExecutor,
    found: &[Discard],
    cancel: &CancellationToken,
) -> Result<HashMap<String, String>, GitError> {
    let mut named: HashMap<String, String> = HashMap::new();
    for part in found.iter().flat_map(|entry| &entry.parts) {
        let Restore::Changes { path, .. } = &part.restore else {
            continue;
        };
        if named.contains_key(path.as_str()) {
            continue;
        }
        let dir = super::restore::worktree_at(executor, path, cancel)
            .await?
            .unwrap_or_default();
        named.insert(path.clone(), dir);
    }
    Ok(named)
}

/// The commit of every stash entry, the oldest included.
async fn stash_entries(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Vec<Oid>, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["stash", "list", "--format=%H"]);
    let out = executor.run(cmd, cancel).await?;
    Ok(out
        .stdout_utf8()
        .lines()
        .filter_map(|line| Oid::from_hex_str(line.trim()).ok())
        .collect())
}

/// The parts' tips that are commits this repository has. A part whose tip
/// is none is taken off the graph (`Look::Absent`): a remote's tag never
/// fetched, a commit gc took. No walk can draw it, so nothing waits for one
/// to — its restore is git's to refuse. One `rev-list --no-walk` of them
/// all (`lost::listed`), which names the commits it finds and passes over
/// what is missing.
async fn present_tips(
    executor: &GitExecutor,
    workdir: &Path,
    found: &[Discard],
    cancel: &CancellationToken,
) -> Result<HashSet<Oid>, GitError> {
    let mut asked: Vec<Oid> = found
        .iter()
        .flat_map(|entry| &entry.parts)
        .filter(|part| part.look != Look::Uncommitted)
        .map(|part| part.tip)
        .collect();
    asked.sort_unstable();
    asked.dedup();
    if asked.is_empty() {
        return Ok(HashSet::new());
    }
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["rev-list", "--no-walk", "--ignore-missing", "--stdin", "--"])
        .input(super::lost::listed(asked));
    let out = executor.run(cmd, cancel).await?;
    Ok(out
        .stdout_utf8()
        .lines()
        .filter_map(|line| Oid::from_hex_str(line.trim()).ok())
        .collect())
}

/// The commits a note's restore would stand a name on, which the walk
/// counts what only they reach from: what it was taken off, and a remote's
/// own tip where it was another.
fn record_tips(line: &records::Line) -> Vec<Oid> {
    if line.is_copy() || line.operation.starts_with("stash ") {
        return Vec::new();
    }
    let mut tips: Vec<Oid> = line.parents.first().copied().into_iter().collect();
    tips.extend(Oid::from_hex_str(line.get("Remote-tip")).ok());
    tips
}

/// The branch and tag names the repository has, which a restore's name
/// keeps clear of (`entries`).
async fn taken_names(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Taken, GitError> {
    let cmd = GitCommand::new().cwd(workdir).args([
        "for-each-ref",
        "--format=%(refname)",
        "refs/heads",
        "refs/tags",
    ]);
    let out = executor.run(cmd, cancel).await?;
    let mut taken = Taken::default();
    for name in out.stdout_utf8().lines() {
        if let Some(branch) = name.strip_prefix("refs/heads/") {
            taken.branches.insert(branch.to_string());
        } else if let Some(tag) = name.strip_prefix("refs/tags/") {
            taken.tags.insert(tag.to_string());
        }
    }
    Ok(taken)
}

/// The worktrees with a HEAD reflog to read: not bare, the folder still
/// there. The one `workdir` stands in reads as `HEAD`, the others by the
/// names git gives every worktree's HEAD (`main-worktree/HEAD`,
/// `worktrees/<id>/HEAD` — git-worktree(1) §REFS).
async fn worktrees_of(
    listed: Vec<WorktreeEntry>,
    workdir: &Path,
) -> Result<Vec<Worktree>, GitError> {
    let workdir = workdir.to_path_buf();
    looked_up("git worktree list", move || {
        let here = std::fs::canonicalize(&workdir).ok();
        listed
            .into_iter()
            .filter(|entry| !entry.bare && !entry.prunable)
            .filter_map(|entry| {
                let path = PathBuf::from(&entry.path);
                let folder = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let is_here = here.is_some() && std::fs::canonicalize(&path).ok() == here;
                let id = if entry.main {
                    super::MAIN_WORKTREE.to_string()
                } else {
                    linked_id(&path)?
                };
                let head = if is_here {
                    "HEAD".to_string()
                } else if entry.main {
                    "main-worktree/HEAD".to_string()
                } else {
                    format!("worktrees/{id}/HEAD")
                };
                let detached_at = entry
                    .head_hex
                    .as_deref()
                    .filter(|_| entry.detached)
                    .and_then(|hex| Oid::from_hex_str(hex).ok());
                Some(Worktree {
                    id,
                    path: entry.path,
                    head,
                    on: entry.branch,
                    label: if is_here {
                        String::new()
                    } else {
                        folder.clone()
                    },
                    folder,
                    detached_at,
                })
            })
            .collect()
    })
    .await
}

/// A linked worktree's name under `$GIT_DIR/worktrees/`: the last part of the
/// `gitdir:` its `.git` file points to (gitrepository-layout(5)), not always
/// its folder's name.
fn linked_id(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path.join(".git")).ok()?;
    let gitdir = text.trim().strip_prefix("gitdir:")?.trim();
    Some(
        Path::new(gitdir)
            .file_name()?
            .to_string_lossy()
            .into_owned(),
    )
}

/// Every branch's reflog and every worktree's HEAD reflog in one `log -g`, by
/// ref: each ref's lines newest first. A ref with no reflog has no lines
/// (exit 0); an unborn HEAD (`HEAD 0000…` in the listing) and a ref gone
/// are passed over (`--ignore-missing`: without it the whole read fails on
/// `bad revision`). Not the remote-tracking refs' reflogs: someone else's
/// force push taken in by a fetch is nothing this repository threw away.
async fn reflogs(
    executor: &GitExecutor,
    workdir: &Path,
    worktrees: &[Worktree],
    cancel: &CancellationToken,
) -> Result<BTreeMap<String, Vec<Line>>, GitError> {
    let mut by_ref: BTreeMap<String, Vec<Line>> = BTreeMap::new();
    let named = every_reflog(worktrees);
    for (reference, line) in reflog_lines(executor, workdir, &named, None, cancel).await? {
        by_ref.entry(reference).or_default().push(line);
    }
    Ok(by_ref)
}

/// What names every reflog read: the branches', and each worktree's HEAD.
fn every_reflog(worktrees: &[Worktree]) -> Vec<&str> {
    std::iter::once("--branches")
        .chain(worktrees.iter().map(|worktree| worktree.head.as_str()))
        .collect()
}

/// One `log -g` of the reflogs `named`, as `parse_lines` reads it: the
/// first `count` lines of them all where a count is given. git takes, each
/// step, the reflog whose next line is the newest by its own time, and
/// stops at the count (`next_reflog_entry`, `reflog-walk.c` at the minimum
/// version's tag) — having read every reflog named whole, so a count saves
/// the walk and the printing, never the reading. `--since` saves less: git
/// walks on to the last line and leaves out what it prints
/// (`get_revision_1`, `revision.c`). The record: code-costs.
async fn reflog_lines(
    executor: &GitExecutor,
    workdir: &Path,
    named: &[&str],
    count: Option<usize>,
    cancel: &CancellationToken,
) -> Result<Vec<(String, Line)>, GitError> {
    let mut cmd = GitCommand::new().cwd(workdir).args([
        "log",
        "--walk-reflogs",
        "--ignore-missing",
        "--date=unix",
        "--format=%H%x1f%gD%x1f%gs",
    ]);
    if let Some(count) = count {
        cmd = cmd.arg(format!("--max-count={count}"));
    }
    let cmd = cmd.args(named.iter().copied()).arg("--");
    let out = executor.run(cmd, cancel).await?;
    Ok(parse_lines(&out.stdout_utf8()))
}

/// How many of the reflogs' first lines a read since a moment asks for
/// first, and how many times as many each time they do not reach back to
/// it. The first is a walk too short to weigh beside the reading every
/// count pays; the steps keep the lines read in vain under a third of
/// those read.
const RECENT_LINES: usize = 4096;
const RECENT_GROWTH: usize = 4;
/// How many refs a read since a moment asks for their one line more by
/// themselves, a git each. Past it they are read by one git, whole: each
/// ask's price is a process, and the one git's is never more than the whole
/// read's own walk of the reflogs.
const LONE_ASKS: usize = 16;

/// The reflogs' lines at or after `since`, as [`reflogs`] gives them, each
/// ref's with the one line under them: what the oldest of them moved off
/// (`branch_moves`, `head_moves`). The reflogs' first lines are asked for,
/// more of them until they reach back past `since` or run out; a ref whose
/// line under is further back than those is asked for it apart
/// (`lines_under`).
///
/// It takes each reflog's lines to be in order of time, as git's weave of
/// them does (`reflog_lines`): a line dated out of order (a clock set back,
/// a commit given its date) can stand before lines of the time, which this
/// read then leaves out, or end the asking early.
async fn recent_reflogs(
    executor: &GitExecutor,
    workdir: &Path,
    worktrees: &[Worktree],
    since: i64,
    cancel: &CancellationToken,
) -> Result<BTreeMap<String, Vec<Line>>, GitError> {
    let named = every_reflog(worktrees);
    let mut count = RECENT_LINES;
    let (lines, whole) = loop {
        let lines = reflog_lines(executor, workdir, &named, Some(count), cancel).await?;
        let whole = lines.len() < count;
        if whole || lines.last().is_some_and(|(_, line)| line.at < since) {
            break (lines, whole);
        }
        count = count.saturating_mul(RECENT_GROWTH);
    };
    let mut by_ref = since_by_ref(lines, since);
    if whole {
        return Ok(by_ref);
    }
    // The refs whose lines read are all of the time, each with how many: its
    // line under is the next one.
    let short: Vec<(String, usize)> = by_ref
        .iter()
        .filter(|(_, lines)| lines.last().is_some_and(|line| line.at >= since))
        .map(|(reference, lines)| (reference.clone(), lines.len()))
        .collect();
    let unders = lines_under(executor, workdir, worktrees, &short, cancel).await?;
    for ((reference, _), under) in short.iter().zip(unders) {
        if let (Some(lines), Some(under)) = (by_ref.get_mut(reference), under) {
            lines.push(under);
        }
    }
    Ok(by_ref)
}

/// The line under each of `short`'s refs' first lines — a ref as
/// `parse_lines` names it, with how many of its lines are held — in their
/// order; none for a reflog that ends there. A few refs are asked side by
/// side, a git and a reflog each, so no ask reads what another has read;
/// more than [`LONE_ASKS`] by one git, their reflogs whole.
///
/// Another look at the reflogs than the one that counted the lines held: a
/// line written between the two shifts the count by one, and the oldest
/// move of the time is left out until the next read.
async fn lines_under(
    executor: &GitExecutor,
    workdir: &Path,
    worktrees: &[Worktree],
    short: &[(String, usize)],
    cancel: &CancellationToken,
) -> Result<Vec<Option<Line>>, GitError> {
    // `parse_lines` names a branch bare, as `--branches` does; asked for by
    // itself it goes by its full name, which no other ref's can be read as.
    let full = |reference: &String| {
        if worktrees.iter().any(|worktree| worktree.head == *reference) {
            reference.clone()
        } else {
            format!("refs/heads/{reference}")
        }
    };
    if short.len() > LONE_ASKS {
        let names: Vec<String> = short.iter().map(|(reference, _)| full(reference)).collect();
        let named: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut own: HashMap<String, Vec<Line>> = HashMap::new();
        for (reference, line) in reflog_lines(executor, workdir, &named, None, cancel).await? {
            own.entry(reference).or_default().push(line);
        }
        return Ok(short
            .iter()
            .map(|(reference, held)| own.get_mut(reference)?.drain(..).nth(*held))
            .collect());
    }
    let asked = short.iter().map(|(reference, held)| {
        let full = full(reference);
        async move {
            let own = reflog_lines(executor, workdir, &[&full], Some(held + 1), cancel).await?;
            Ok(own.into_iter().nth(*held).map(|(_, under)| under))
        }
    });
    side_by_side(asked.collect()).await
}

/// Every one of `asked` under way at once: their answers in the order
/// asked, or the first failure met.
async fn side_by_side<T>(
    asked: Vec<impl Future<Output = Result<T, GitError>>>,
) -> Result<Vec<T>, GitError> {
    let mut running: Vec<_> = asked.into_iter().map(|ask| (Box::pin(ask), None)).collect();
    std::future::poll_fn(|cx| {
        let mut waiting = false;
        for (ask, answer) in &mut running {
            if answer.is_some() {
                continue;
            }
            match ask.as_mut().poll(cx) {
                Poll::Ready(Ok(found)) => *answer = Some(found),
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Pending => waiting = true,
            }
        }
        if waiting {
            return Poll::Pending;
        }
        let answers = running.iter_mut().filter_map(|(_, answer)| answer.take());
        Poll::Ready(Ok(answers.collect()))
    })
    .await
}

/// `lines` (newest first across the refs) by ref: each ref's lines at or
/// after `since` and the first one before them, a ref with none at or after
/// it left out.
fn since_by_ref(lines: Vec<(String, Line)>, since: i64) -> BTreeMap<String, Vec<Line>> {
    let mut by_ref: BTreeMap<String, Vec<Line>> = BTreeMap::new();
    for (reference, line) in lines {
        let kept = by_ref.entry(reference).or_default();
        if kept.last().is_none_or(|last| last.at >= since) {
            kept.push(line);
        }
    }
    by_ref.retain(|_, lines| lines.first().is_some_and(|line| line.at >= since));
    by_ref
}

/// The moves that left commits no ref reaches, newest first, with what only
/// the old tip reaches: each branch's move once, its own line before
/// HEAD's — HEAD holds the same move under the same name and old tip, or
/// the same old and new tips where the branch was renamed since. Two
/// branches moved off one tip are two moves (one rebase moving both with
/// `--update-refs`). A move onto a commit the old tip is an ancestor of took
/// nothing: what it left is the later move's.
fn settle(mut by_branch: Vec<Move>, mut by_head: Vec<Move>, walked: &Walked) -> Vec<Settled> {
    by_branch.sort_by_key(|found| Reverse(found.at));
    by_head.sort_by_key(|found| Reverse(found.at));
    let took = |found: &Move| walked.holds(&found.old) && !walked.reaches(&found.new, &found.old);
    let mut named = HashSet::new();
    let mut spans = HashSet::new();
    let mut kept: Vec<Move> = Vec::new();
    for found in by_branch.into_iter().filter(took) {
        if named.insert((found.name.clone(), found.old)) {
            spans.insert((found.old, found.new));
            kept.push(found);
        }
    }
    for found in by_head.into_iter().filter(took) {
        if !spans.contains(&(found.old, found.new)) && named.insert((found.name.clone(), found.old))
        {
            kept.push(found);
        }
    }
    kept.into_iter()
        .map(|found| Settled {
            lost: walked.only_from(&found.old),
            found,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discards::DiscardKind;

    fn oid(byte: u8) -> Oid {
        Oid::from_hex_str(&format!("{byte:02x}").repeat(20)).expect("test oid")
    }

    fn moved(kind: DiscardKind, name: &str, at: i64, old: u8, new: u8) -> Move {
        Move {
            kind,
            name: name.to_string(),
            worktree: String::new(),
            worktree_path: String::new(),
            at,
            old: oid(old),
            new: oid(new),
            detached: false,
        }
    }

    /// 3 → 2 → 1 nobody reaches; 5 → 4 the same, 4 forked off a reached 9.
    fn walked() -> Walked {
        let mut walked = Walked::default();
        walked.add(oid(3), vec![oid(2)]);
        walked.add(oid(2), vec![oid(1)]);
        walked.add(oid(1), vec![oid(9)]);
        walked.add(oid(5), vec![oid(4)]);
        walked.add(oid(4), vec![oid(9)]);
        walked
    }

    #[test]
    fn the_worktrees_are_looked_up_off_the_runtime_s_workers() {
        let dir = crate::temp::dir();
        let looking = worktrees_of(Vec::new(), dir.path());
        let found = crate::wait::answered_off_the_workers("the worktrees", looking);
        assert!(found.expect("a look").is_empty());
    }

    #[test]
    fn the_entries_worktrees_are_looked_up_off_the_runtime_s_workers() {
        let dir = crate::temp::dir();
        let looking = entries_of(
            Vec::new(),
            records::Read::default(),
            Vec::new(),
            Walked::default(),
            Taken::default(),
            dir.path(),
        );
        let found = crate::wait::answered_off_the_workers("the entries", looking);
        assert!(found.expect("a look").is_empty());
    }

    #[test]
    fn the_same_move_in_a_branch_and_head_is_the_branchs_entry() {
        let found = settle(
            vec![moved(DiscardKind::Reset, "main", 20, 3, 9)],
            vec![
                moved(DiscardKind::Reset, "main", 20, 3, 9),
                moved(DiscardKind::Amend, "gone", 10, 5, 9),
            ],
            &walked(),
        );
        let seen: Vec<(&str, usize)> = found
            .iter()
            .map(|d| (d.found.name.as_str(), d.lost.len()))
            .collect();
        assert_eq!(seen, vec![("main", 3), ("gone", 2)]);
    }

    #[test]
    fn a_move_off_a_reached_tip_or_onto_its_own_descendant_is_not_an_entry() {
        let found = settle(
            vec![
                moved(DiscardKind::Reset, "main", 30, 9, 1),
                moved(DiscardKind::Reset, "main", 20, 1, 3),
            ],
            Vec::new(),
            &walked(),
        );
        assert!(found.is_empty());
    }

    #[test]
    fn a_read_since_a_moment_keeps_each_refs_lines_of_it_and_the_one_under() {
        let line = |byte: u8, at: i64| Line {
            new: oid(byte),
            at,
            message: String::new(),
        };
        let named = |name: &str, line: Line| (name.to_string(), line);
        // Newest first across the refs, as git weaves them.
        let lines = vec![
            named("main", line(1, 90)),
            named("topic", line(2, 80)),
            named("main", line(3, 50)),
            named("main", line(4, 40)),
            named("old", line(5, 30)),
            named("old", line(6, 20)),
        ];
        let by_ref = since_by_ref(lines, 60);
        let seen: Vec<(&str, Vec<i64>)> = by_ref
            .iter()
            .map(|(name, lines)| (name.as_str(), lines.iter().map(|l| l.at).collect()))
            .collect();
        assert_eq!(
            seen,
            vec![("main", vec![90, 50]), ("topic", vec![80])],
            "main's with the one line under, topic's with none read yet, old's left out"
        );
    }
}
