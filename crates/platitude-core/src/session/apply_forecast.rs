//! What applying a stash-shaped commit — its first parent the base, its tree
//! the work — onto the index here would write, read before anything is
//! written: the merge `git stash apply` makes (the base, the index's tree,
//! the commit's tree), made by `merge-tree` to the object store alone. That
//! is ort's merge, on the same three trees, on every supported git
//! (`builtin/stash.c` `merge_ort_nonrecursive`, 2.43 and 2.55). Shared by a
//! stash entry's apply (`session::stash_landing`) and another worktree's
//! (`session::carried_apply`).
//!
//! **What is kept safe is read off what the merge writes, never off the
//! paths the commit names**: git's merge follows a rename made here since
//! the work was put aside, and writes the change to the new name
//! (`stash_apply::landing::a_change_git_carries_onto_a_renamed_file_deleted_here_turns_the_apply_down`).
//! Common to both applies:
//!
//! - a file deleted here that the merge writes turns the apply down
//!   ([`deleted_under`]): git takes a missing file as up to date and writes
//!   over the deletion without a word (unpack-trees.c `verify_uptodate_1`);
//! - a file the merge writes where the index here has none goes through
//!   git's merge only where no ignore rule here covers its path ([`lift`]):
//!   an untracked or ignored file can stand there, or come to by the time
//!   git runs — made by a build —, and git's merge writes over an ignored
//!   one, while it turns the whole apply down over any other. So such a
//!   file is taken out of what git applies and written apart by
//!   `checkout-index`, which writes over nothing (`discards::put_untracked`),
//!   its conflict put in the index as git's merge would leave it
//!   ([`mark_unmerged`]). One that cannot be taken out as the merge would
//!   write it — the merge puts it elsewhere than the commit holds it, in a
//!   folder moved since, or with a change made since to a file the commit
//!   renames — is left to git's merge where no ignore rule covers it, and
//!   turns the apply down where one does ([`Lift::OverIgnored`]; user
//!   decision — ask before changing).
//!
//! What stands in the tracked files' way is git's to find as it runs: it
//! checks each file it writes against the index first.

use std::collections::{HashMap, HashSet};

use super::*;
use crate::discards;
use crate::status::StatusItem;

/// How the merge changes a path's entry against the index it is read onto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Written {
    /// The index has none; the merge leaves a file there.
    Added,
    /// Both have one, otherwise.
    Changed,
    /// The index has one; the merge leaves none.
    Removed,
}

/// What the merge of a commit onto an index tree leaves ([`forecast`]).
#[derive(Debug, Clone)]
pub(super) struct Forecast {
    /// The tree it leaves, a conflicted file as git writes it.
    pub(super) result: Oid,
    /// Each path it leaves unmerged, with the entries it stages there:
    /// `ls-files --stage` records (`<mode> <object> <stage>\t<path>`).
    pub(super) unmerged: Vec<(Vec<u8>, Vec<Vec<u8>>)>,
    /// Each path whose entry it changes, as git spells it.
    pub(super) written: HashMap<Vec<u8>, Written>,
}

impl Forecast {
    /// The paths it leaves unmerged, as git spells them.
    pub(super) fn conflicted(&self) -> Vec<String> {
        self.unmerged
            .iter()
            .map(|(path, _)| String::from_utf8_lossy(path).into_owned())
            .collect()
    }

    /// How it changes `path`, if it does.
    pub(super) fn writes(&self, path: &str) -> Option<Written> {
        self.written.get(path.as_bytes()).copied()
    }

    /// Whether it changes `path`'s entry or leaves it unmerged.
    pub(super) fn touches(&self, path: &str) -> bool {
        self.writes(path).is_some() || self.unmerged.iter().any(|(at, _)| at == path.as_bytes())
    }

    /// The files it leaves where the index has none, sorted.
    fn added(&self) -> Vec<Vec<u8>> {
        let mut added: Vec<Vec<u8>> = self
            .written
            .iter()
            .filter(|(_, written)| **written == Written::Added)
            .map(|(path, _)| path.clone())
            .collect();
        added.sort();
        added
    }
}

/// The merge `git stash apply` makes of the stash-shaped `commit` onto the
/// index tree `onto`, read to the object store alone.
pub(super) async fn forecast(
    exec: &GitExecutor,
    workdir: &Path,
    commit: Oid,
    onto: Oid,
    cancel: &CancellationToken,
) -> Result<Forecast, GitError> {
    let ours = commit_holding(exec, workdir, onto, cancel).await?;
    // Exit 1 is a merge with conflicts.
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["merge-tree", "--write-tree", "--no-messages", "-z"])
        .arg(format!("--merge-base={}^1", commit.to_hex()))
        .arg(ours.to_hex())
        .arg(commit.to_hex())
        .answers_by_code(1);
    let command = cmd.describe();
    let out = exec.run_unchecked(cmd, cancel).await?;
    if out.code > 1 {
        return Err(GitError::Failed {
            command,
            code: out.code,
            stderr: out.failure_message(),
        });
    }
    // The tree first, then a conflicted entry a record.
    let mut records = out.stdout.split(|b| *b == 0).filter(|r| !r.is_empty());
    let result = records
        .next()
        .and_then(|tree| Oid::from_hex(tree).ok())
        .ok_or_else(|| GitError::UnexpectedOutput {
            command: "git merge-tree".to_string(),
            message: "no tree came back".to_string(),
        })?;
    let mut unmerged: Vec<(Vec<u8>, Vec<Vec<u8>>)> = Vec::new();
    for record in records {
        let Some(tab) = record.iter().position(|b| *b == b'\t') else {
            continue;
        };
        let path = record[tab + 1..].to_vec();
        match unmerged.iter_mut().find(|(at, _)| *at == path) {
            Some((_, stages)) => stages.push(record.to_vec()),
            None => unmerged.push((path, vec![record.to_vec()])),
        }
    }
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["diff-tree", "-r", "-z", "--no-renames", "--name-status"])
        .arg(onto.to_hex())
        .arg(result.to_hex());
    let out = exec.run(cmd, cancel).await?;
    let mut fields = out.stdout.split(|b| *b == 0).filter(|f| !f.is_empty());
    let mut written = HashMap::new();
    while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
        let how = match status {
            b"A" => Written::Added,
            b"D" => Written::Removed,
            _ => Written::Changed,
        };
        written.insert(path.to_vec(), how);
    }
    Ok(Forecast {
        result,
        unmerged,
        written,
    })
}

/// A commit whose tree is `index`, for `merge-tree`, which takes commits
/// alone on the minimum (trees from 2.45): HEAD where the index holds its
/// tree, else one made on it, under an identity of its own — nothing names
/// it, and an author unset here would turn `commit-tree` down.
async fn commit_holding(
    exec: &GitExecutor,
    workdir: &Path,
    index: Oid,
    cancel: &CancellationToken,
) -> Result<Oid, GitError> {
    // Exit 1 is a HEAD with no commit.
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["rev-parse", "--verify", "-q", "HEAD^{commit}"])
        .answers_by_code(1);
    let out = exec.run_unchecked(cmd, cancel).await?;
    let head = match out.code {
        0 => Some(oid_of(&out.stdout_utf8(), "git rev-parse")?),
        1 => None,
        code => {
            return Err(GitError::Failed {
                command: "git rev-parse --verify -q HEAD^{commit}".to_string(),
                code,
                stderr: out.failure_message(),
            });
        }
    };
    if let Some(head) = head {
        let cmd = GitCommand::new()
            .cwd(workdir)
            .args(["rev-parse", "--verify"])
            .arg(format!("{}^{{tree}}", head.to_hex()));
        let out = exec.run(cmd, cancel).await?;
        if oid_of(&out.stdout_utf8(), "git rev-parse")? == index {
            return Ok(head);
        }
    }
    let mut cmd = GitCommand::new()
        .cwd(workdir)
        .args(["commit-tree", &index.to_hex()]);
    if let Some(head) = head {
        cmd = cmd.args(["-p", &head.to_hex()]);
    }
    let cmd = cmd
        .args(["-m", "the index a stash entry's apply lands on"])
        .env("GIT_AUTHOR_NAME", "Platitude GG")
        .env("GIT_AUTHOR_EMAIL", "")
        .env("GIT_COMMITTER_NAME", "Platitude GG")
        .env("GIT_COMMITTER_EMAIL", "");
    let out = exec.run(cmd, cancel).await?;
    oid_of(&out.stdout_utf8(), "git commit-tree")
}

/// The object id `command` answered with alone.
fn oid_of(said: &str, command: &str) -> Result<Oid, GitError> {
    Oid::from_hex_str(said.trim()).map_err(|_| GitError::UnexpectedOutput {
        command: command.to_string(),
        message: "no object id came back".to_string(),
    })
}

/// The files deleted here, staged or not, that the merge writes as files —
/// git would write over the deletion without a word, so the apply is turned
/// down (the module doc). One the merge removes, or leaves as the index
/// has it, keeps its deletion.
pub(super) fn deleted_under(items: &[StatusItem], reading: &Forecast) -> Vec<String> {
    items
        .iter()
        .filter_map(|item| match item {
            StatusItem::Tracked {
                unstaged: 'D',
                path,
                ..
            } if reading.writes(path) == Some(Written::Changed) => Some(path.clone()),
            _ => None,
        })
        .collect()
}

/// [`lift`]'s answer.
#[derive(Debug, Clone)]
pub(super) enum Lift {
    Apart(Lifted),
    /// Files the merge writes where the index here has none, which cannot
    /// be taken out of git's merge, where an ignore rule here covers them.
    OverIgnored(Vec<String>),
}

/// A stash-shaped commit taken apart for its apply ([`lift`]).
#[derive(Debug, Clone)]
pub(super) struct Lifted {
    /// What git applies: the commit less the files lifted out.
    pub(super) applied: Oid,
    /// What is written apart once that landed: the files lifted out, and a
    /// stash entry's untracked files; `None` where there are none
    /// (`discards::EntryApart`).
    pub(super) files: Option<Oid>,
    /// The files lifted out.
    pub(super) paths: Vec<Vec<u8>>,
    /// The lifted files the merge leaves unmerged, with their stages.
    pub(super) unmerged: Vec<(Vec<u8>, Vec<Vec<u8>>)>,
    /// Files the merge writes where the index here has none that git writes
    /// itself: no ignore rule here covers them. Anything standing at one
    /// git turns the whole apply down over.
    pub(super) through_git: Vec<Vec<u8>>,
}

/// `commit` taken apart for its apply onto the index tree `onto`, which
/// `reading` read it onto: each file the merge leaves where the index has
/// none lifted out of what git applies, to be written apart (the module
/// doc), where the merge writes it as the commit holds it and lifting it
/// changes nothing else the merge makes. The rest — the merge writes it
/// elsewhere, or lifting would change what it makes of a rename — git
/// writes itself; where an ignore rule here covers one of those, nothing
/// is applied. A stash entry's untracked files come apart with them.
pub(super) async fn lift(
    exec: &GitExecutor,
    repo: &RepoInfo,
    commit: Oid,
    onto: Oid,
    reading: &Forecast,
    cancel: &CancellationToken,
) -> Result<Lift, GitError> {
    let added = reading.added();
    let mut through_git: Vec<Vec<u8>> = Vec::new();
    let mut apart: Vec<Vec<u8>> = added.clone();
    if !added.is_empty() {
        let tree = format!("{}^{{tree}}", commit.to_hex());
        let otherwise =
            differing(exec, &repo.workdir, &tree, &reading.result.to_hex(), cancel).await?;
        (through_git, apart) = added
            .iter()
            .cloned()
            .partition(|path| otherwise.contains(path));
    }
    let mut parts =
        discards::entry_apart(exec, &repo.workdir, &repo.git_dir, commit, &apart, cancel).await?;
    if !apart.is_empty()
        && !faithful(exec, repo, parts.applied, onto, reading, &apart, cancel).await?
    {
        through_git = added;
        apart = Vec::new();
        parts =
            discards::entry_apart(exec, &repo.workdir, &repo.git_dir, commit, &[], cancel).await?;
    }
    let ignored = ignored_among(exec, &repo.workdir, &through_git, cancel).await?;
    if !ignored.is_empty() {
        return Ok(Lift::OverIgnored(ignored));
    }
    let lifted: HashSet<&[u8]> = apart.iter().map(Vec::as_slice).collect();
    let unmerged = reading
        .unmerged
        .iter()
        .filter(|(path, _)| lifted.contains(path.as_slice()))
        .cloned()
        .collect();
    Ok(Lift::Apart(Lifted {
        applied: parts.applied,
        files: parts.files,
        paths: apart,
        unmerged,
        through_git,
    }))
}

/// Whether `applied` — the commit less the files `apart` — merges onto
/// `onto` as the whole commit does (`reading`) but for those files: the
/// tree differs at them alone, and the other unmerged paths stay. A path
/// both leave unmerged on the same stages is the same conflict: the file
/// differs only in its markers, which `merge-tree` labels with the commit
/// it was handed.
async fn faithful(
    exec: &GitExecutor,
    repo: &RepoInfo,
    applied: Oid,
    onto: Oid,
    reading: &Forecast,
    apart: &[Vec<u8>],
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let rest = forecast(exec, &repo.workdir, applied, onto, cancel).await?;
    let gone = differing(
        exec,
        &repo.workdir,
        &reading.result.to_hex(),
        &rest.result.to_hex(),
        cancel,
    )
    .await?;
    let stages = |forecast: &Forecast, path: &[u8]| {
        forecast
            .unmerged
            .iter()
            .find(|(at, _)| at == path)
            .map(|(_, stages)| stages.clone())
    };
    let gone: HashSet<Vec<u8>> = gone
        .into_iter()
        .filter(|path| {
            stages(reading, path).is_none() || stages(reading, path) != stages(&rest, path)
        })
        .collect();
    let lifted: HashSet<Vec<u8>> = apart.iter().cloned().collect();
    let kept: HashSet<&[u8]> = reading
        .unmerged
        .iter()
        .map(|(path, _)| path.as_slice())
        .filter(|path| !lifted.contains(*path))
        .collect();
    let left: HashSet<&[u8]> = rest
        .unmerged
        .iter()
        .map(|(path, _)| path.as_slice())
        .collect();
    Ok(gone == lifted && kept == left)
}

/// The paths among `paths` an ignore rule here covers, git's spelling.
async fn ignored_among(
    exec: &GitExecutor,
    workdir: &Path,
    paths: &[Vec<u8>],
    cancel: &CancellationToken,
) -> Result<Vec<String>, GitError> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let input: Vec<u8> = paths
        .iter()
        .flat_map(|path| path.iter().copied().chain([0]))
        .collect();
    // Exit 1 is none of them ignored.
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["check-ignore", "-z", "--stdin"])
        .input(input)
        .answers_by_code(1);
    let command = cmd.describe();
    let out = exec.run_unchecked(cmd, cancel).await?;
    if out.code > 1 {
        return Err(GitError::Failed {
            command,
            code: out.code,
            stderr: out.failure_message(),
        });
    }
    Ok(out
        .stdout
        .split(|b| *b == 0)
        .filter(|path| !path.is_empty())
        .map(|path| String::from_utf8_lossy(path).into_owned())
        .collect())
}

/// The files at `paths` git's apply left staged as new — each whose index
/// entry is still the one the tree `tree` holds there — taken out of the
/// index again, to land untracked as the files written apart do. One
/// another git changed since stays as it is.
pub(super) async fn unstage_new(
    exec: &GitExecutor,
    workdir: &Path,
    tree: Oid,
    paths: &[Vec<u8>],
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    if paths.is_empty() {
        return Ok(());
    }
    let landed = tree_records(exec, workdir, tree, paths, cancel).await?;
    let now = records_at(exec, workdir, paths, cancel).await?;
    let gone: Vec<u8> = landed
        .iter()
        .filter(|record| {
            let at = record_path(record);
            let here: Vec<&Vec<u8>> = now.iter().filter(|r| record_path(r) == at).collect();
            matches!(here.as_slice(), [one] if one == record)
        })
        .flat_map(|record| record_path(record).iter().copied().chain([0]))
        .collect();
    if gone.is_empty() {
        return Ok(());
    }
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["update-index", "--force-remove", "-z", "--stdin"])
        .input(gone);
    exec.run(cmd, cancel).await.map(drop)
}

/// The paths whose entry differs between the trees `from` and `to`.
async fn differing(
    exec: &GitExecutor,
    workdir: &Path,
    from: &str,
    to: &str,
    cancel: &CancellationToken,
) -> Result<HashSet<Vec<u8>>, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["diff-tree", "-r", "-z", "--no-renames", "--name-only"])
        .arg(from)
        .arg(to)
        .arg("--");
    let out = exec.run(cmd, cancel).await?;
    Ok(out
        .stdout
        .split(|b| *b == 0)
        .filter(|path| !path.is_empty())
        .map(<[u8]>::to_vec)
        .collect())
}

/// The entries the worktree's index holds at `paths`: `ls-files --stage`
/// records, as [`Forecast::unmerged`]'s.
pub(super) async fn records_at(
    exec: &GitExecutor,
    workdir: &Path,
    paths: &[Vec<u8>],
    cancel: &CancellationToken,
) -> Result<Vec<Vec<u8>>, GitError> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["ls-files", "--stage", "-z", "--"])
        .args(
            paths
                .iter()
                .map(|path| crate::process::literal_pathspec(&String::from_utf8_lossy(path))),
        );
    let out = exec.run(cmd, cancel).await?;
    Ok(out
        .stdout
        .split(|b| *b == 0)
        .filter(|record| !record.is_empty())
        .map(<[u8]>::to_vec)
        .collect())
}

/// `records` put in the worktree's index as they are, in one run of
/// `update-index`: all of them or, where it fails, none.
pub(super) async fn put_records(
    exec: &GitExecutor,
    workdir: &Path,
    records: &[Vec<u8>],
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    if records.is_empty() {
        return Ok(());
    }
    let input: Vec<u8> = records
        .iter()
        .flat_map(|record| record.iter().copied().chain([0]))
        .collect();
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["update-index", "-z", "--index-info"])
        .input(input);
    exec.run(cmd, cancel).await.map(drop)
}

/// The files at `paths` staged as the tree `tree` holds them, each where the
/// index still has nothing at it: a file the merge adds, written apart, left
/// in the index as git's apply leaves a new one.
pub(super) async fn stage_added(
    exec: &GitExecutor,
    workdir: &Path,
    tree: Oid,
    paths: &[Vec<u8>],
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    if paths.is_empty() {
        return Ok(());
    }
    let taken: HashSet<Vec<u8>> = records_at(exec, workdir, paths, cancel)
        .await?
        .iter()
        .map(|record| record_path(record).to_vec())
        .collect();
    let records: Vec<Vec<u8>> = tree_records(exec, workdir, tree, paths, cancel)
        .await?
        .into_iter()
        .filter(|record| !taken.contains(record_path(record)))
        .collect();
    put_records(exec, workdir, &records, cancel).await
}

/// The entries the tree `tree` holds at `paths`, as stage-0 index records
/// (`<mode> <object> 0\t<path>`).
pub(super) async fn tree_records(
    exec: &GitExecutor,
    workdir: &Path,
    tree: Oid,
    paths: &[Vec<u8>],
    cancel: &CancellationToken,
) -> Result<Vec<Vec<u8>>, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["ls-tree", "-r", "-z", "--full-tree"])
        .arg(tree.to_hex())
        .arg("--")
        .args(
            paths
                .iter()
                .map(|path| crate::process::literal_pathspec(&String::from_utf8_lossy(path))),
        );
    let out = exec.run(cmd, cancel).await?;
    // `<mode> <type> <object>\t<path>` to `<mode> <object> 0\t<path>`.
    Ok(out
        .stdout
        .split(|b| *b == 0)
        .filter_map(|line| {
            let tab = line.iter().position(|b| *b == b'\t')?;
            let path = &line[tab + 1..];
            let mut head = line[..tab].split(|b| *b == b' ');
            let (mode, object) = (head.next()?, head.nth(1)?);
            Some([mode, b" ", object, b" 0\t", path].concat())
        })
        .collect())
}

/// The path an index record names.
pub(super) fn record_path(record: &[u8]) -> &[u8] {
    record
        .iter()
        .position(|b| *b == b'\t')
        .map_or(&[][..], |tab| &record[tab + 1..])
}

/// The lifted files the merge leaves unmerged that were written apart —
/// `placed` — left unmerged in the index as git's merge leaves them, each
/// where the index still has nothing at it: the conflict git's own apply
/// would leave, its file written over nothing. Answers the paths so left.
pub(super) async fn mark_unmerged(
    exec: &GitExecutor,
    workdir: &Path,
    unmerged: &[(Vec<u8>, Vec<Vec<u8>>)],
    placed: &HashSet<Vec<u8>>,
    cancel: &CancellationToken,
) -> Result<Vec<String>, GitError> {
    let wanted: Vec<Vec<u8>> = unmerged
        .iter()
        .map(|(path, _)| path.clone())
        .filter(|path| placed.contains(path))
        .collect();
    let taken: HashSet<Vec<u8>> = records_at(exec, workdir, &wanted, cancel)
        .await?
        .iter()
        .map(|record| record_path(record).to_vec())
        .collect();
    let mut marked = Vec::new();
    let mut records = Vec::new();
    for (path, stages) in unmerged {
        if wanted.contains(path) && !taken.contains(path) {
            marked.push(String::from_utf8_lossy(path).into_owned());
            records.extend(stages.iter().cloned());
        }
    }
    put_records(exec, workdir, &records, cancel).await?;
    Ok(marked)
}
