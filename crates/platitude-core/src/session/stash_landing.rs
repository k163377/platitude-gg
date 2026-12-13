//! A stash entry applied as `writes::StashWrite::Apply` and `Pop` apply it:
//! its tracked part by `git stash apply`, read first for what its merge
//! writes (`session::apply_forecast`), and its new files apart, only once
//! that has landed (`discards::put_untracked`), as another worktree's
//! untracked files go in (`session::carried_apply`). **The new files are the
//! entry's untracked files and the files its merge leaves where the index
//! here has none — the ones it adds, and a change to one deleted here —, and
//! they land untracked**, the change to a deleted one conflicted as git's
//! merge leaves it — an entry's untracked files are added before the push
//! (`stash::Untracked::Added`), and staged or not they land as one (user
//! decision — ask before changing). One the merge puts elsewhere than the
//! entry holds it — in a folder moved since, or a file the entry renames
//! with a change made since — git writes itself where no ignore rule here
//! covers it (`apply_forecast::lift`), and it is taken out of the index
//! once it landed.
//!
//! Apart because git's own apply of the whole entry is no way to put them:
//! it writes the untracked files after turning the tracked part down over
//! work here (`do_apply_stash` jumps to `restore_untracked` when its merge
//! fails), and turns them down where a file stands only after the tracked
//! part went in (measured on 2.55, `session_integration::stash_apply`); a
//! file the entry adds it turns the whole apply down over where any file
//! but an ignored one stands, and writes over an ignored one
//! (`stash_integration::an_entrys_added_file_meets_what_stands_at_its_path`,
//! 2.43 and 2.55, every form of apply and pop); and a change to a file
//! deleted here it writes over an ignored one, the content standing kept by
//! no stage (measured on 2.55, `session_integration::stash_apply`).
//!
//! **A new file of the entry where a file stands once the tracked part
//! landed is left out, and the rest goes in** (user decision — ask before
//! changing): the file standing is not written over, the entry keeps its
//! own — a pop's entry stays in the list —, and the landing tells which
//! ([`Applied::left`]). One of the same content is in place already. Read
//! off the working tree as the tracked part left it, so a file it wrote, or
//! a folder it emptied and git took away, is as git left it — and so is a
//! file a build made there since the apply was read. What stands in the
//! tracked part's own way is git's to find, and with the new files apart
//! its refusal writes nothing.
//!
//! A file made here between that read and the write turns the new files
//! down once the tracked part is in: a report of its own
//! ([`report::stash_half_applied`]), the entry kept — a pop's too.

use std::collections::HashSet;

use super::apply_forecast::{self, Forecast, Lift, Lifted};
use super::stash_round::{index_tree, landing_on};

use super::*;
use crate::discards;
use crate::stash;
use crate::status::{self, StatusItem};

/// How an entry's apply landed ([`apply_entry`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Landed {
    Clean,
    /// On conflicts, which git keeps the entry for: standing as unmerged
    /// paths, or settled by a recorded resolution — `rerere.autoupdate`
    /// stages it and leaves none unmerged, though git still answers 1.
    Conflicted,
}

/// What an entry's apply did ([`apply_entry`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Applied {
    pub(super) landed: Landed,
    /// New files of the entry left out: a file of other content, or
    /// anything else, stood where they go (git's spelling).
    pub(super) left: Vec<String>,
    /// The paths standing unmerged once it landed: none of them a file that
    /// held work here.
    pub(super) conflicted: Vec<String>,
    /// Work staged for the apply that git would not unstage again once it
    /// landed: still staged, the entry's change unstaged over it as git's
    /// apply leaves the index ([`report::stash_left_staged`]). The entry
    /// holds what it held, and a pop keeps it.
    pub(super) staged: Vec<String>,
}

/// The entry `oid` applied to `repo`'s worktree (the module doc). **Each
/// write goes ahead on what was read for it, and nothing is written past a
/// read that fails**:
///
/// - nothing is written while the index holds unmerged paths as the press
///   reads it, whatever settles them after
///   ([`report::stash_over_conflicts`]); nor where the merge would write over
///   a deletion here (`apply_forecast::deleted_under`; user decision — ask
///   before changing) or conflict in a file
///   that holds work here (user decision — ask before changing;
///   [`report::stash_over_work`]); nor where git's merge would write a new
///   file itself under an ignore rule here ([`report::stash_over_ignored`])
///   or where anything stands ([`report::stash_over_work`]: git would turn
///   the whole apply down over it);
/// - unstaged work here on a file the merge writes, with nothing staged, is
///   staged for it — git turns the apply down over unstaged work on a file
///   it writes and takes it in over staged work (measured on 2.55) —: read
///   in an index of its own first, the merge read again with it staged,
///   then put in the worktree's in one run, which puts all of it or none
///   ([`Staging`]). Not a file added with intent (`git add -N`): staging it
///   fills its entry, which no tree holds to put back, and git turns the
///   apply down over any such entry anyway (`merge-ort-wrappers.c`
///   `unclean`). Never a deletion: the merge writing over one turns the
///   apply down, and one it removes or leaves stands;
/// - git's apply runs only on the index those reads were of
///   ([`report::stash_index_changed`] where it moved since). A non-zero end of
///   it is a landing where the index moved under it — unmerged paths, or a
///   resolution git staged — and a refusal where it did not: up to 2.55
///   both exit 1 (`stash::apply`). One whose index cannot be read after is
///   no answer either way, and comes back as that read's failure, nothing
///   taken back and a pop's entry kept;
/// - the stage is taken back on every way out after it, never off a
///   conflicted file ([`Staging::take_back`]); the new files git wrote
///   itself are taken out of the index where their entry is still the one
///   git left (`apply_forecast::unstage_new`).
///
/// **Conflicts in files that hold work here turn the apply down with nothing
/// written** (user decision — ask before changing), read as the merge git's
/// apply makes (`session::apply_forecast`), so what is read is what the
/// apply would leave, unless the tree changes between the two. Conflicts
/// elsewhere land, as git's do. A file deleted here between the read and
/// git's run is git's to write over, and an index changed in that instant
/// git's to merge onto.
pub(super) async fn apply_entry(
    exec: &GitExecutor,
    repo: &RepoInfo,
    oid: Oid,
    cancel: &CancellationToken,
) -> Result<Applied, GitError> {
    let Read {
        here,
        staging,
        reading,
        lifted,
    } = read_apply(exec, repo, oid, cancel).await?;
    // The writes, each on what was read for it.
    staging.put(exec, repo, cancel).await?;
    match index_tree(exec, repo, cancel).await {
        Ok(now) if now == staging.onto => {}
        Ok(_) => {
            let moved = report::stash_index_changed();
            return Err(staging.taken_back(exec, repo, moved, cancel).await);
        }
        Err(error) => return Err(staging.taken_back(exec, repo, error, cancel).await),
    }
    let (mut landed, mut conflicted) =
        match stash::apply(exec, &repo.workdir, lifted.applied, cancel).await {
            Ok(()) => (Landed::Clean, Vec::new()),
            // A landing not read is no refusal: nothing is taken back.
            Err(error) => match landing_on(exec, repo, staging.onto, cancel).await? {
                Some(conflicted) => (Landed::Conflicted, conflicted),
                None => {
                    let refused = report::stash_refused(error, &in_the_way(&here, &reading));
                    return Err(staging.taken_back(exec, repo, refused, cancel).await);
                }
            },
        };
    // Never a conflicted file's: taking its stage back would take its
    // stages away.
    let back: Vec<String> = staging
        .carried
        .iter()
        .filter(|path| !conflicted.contains(path))
        .cloned()
        .collect();
    // On a conflict git leaves its merge of each other file staged
    // (`do_apply_stash` resets the index only on a clean landing): that
    // entry is the apply's own too, the merge it read.
    let merged = match landed {
        Landed::Clean => Vec::new(),
        Landed::Conflicted => {
            let paths: Vec<Vec<u8>> = back.iter().map(|path| path.as_bytes().to_vec()).collect();
            apply_forecast::tree_records(exec, &repo.workdir, reading.result, &paths, cancel)
                .await?
        }
    };
    let mut staged = match staging.take_back(exec, repo, &back, &merged, cancel).await {
        Ok(()) => Vec::new(),
        Err(error) => {
            tracing::warn!(%error, "the work a stash entry's apply staged, unstaged again");
            back
        }
    };
    // git's new files land untracked as the ones written apart do; a
    // conflicted one stays as git left it.
    let new: Vec<Vec<u8>> = lifted
        .through_git
        .iter()
        .filter(|path| !conflicted.contains(&String::from_utf8_lossy(path).into_owned()))
        .cloned()
        .collect();
    if let Err(error) =
        apply_forecast::unstage_new(exec, &repo.workdir, reading.result, &new, cancel).await
    {
        tracing::warn!(%error, "the new files a stash entry's apply staged, unstaged again");
        staged.extend(
            new.iter()
                .map(|path| String::from_utf8_lossy(path).into_owned()),
        );
    }
    // After a conflict too, as git's own apply writes the untracked files.
    let placed = match lifted.files {
        Some(tree) => put_untracked(exec, repo, tree, cancel).await?,
        None => Placed::default(),
    };
    // Only a file written here: one of the same content standing already
    // is in place, nothing to conflict over.
    let written: HashSet<Vec<u8>> = placed.put.iter().cloned().collect();
    let marked =
        apply_forecast::mark_unmerged(exec, &repo.workdir, &lifted.unmerged, &written, cancel)
            .await
            .map_err(report::stash_half_applied)?;
    if !marked.is_empty() {
        landed = Landed::Conflicted;
        conflicted.extend(marked);
    }
    let left = placed
        .left
        .iter()
        .map(|path| String::from_utf8_lossy(path).into_owned())
        .collect();
    Ok(Applied {
        landed,
        left,
        conflicted,
        staged,
    })
}

/// What an entry's apply reads before it writes ([`read_apply`]).
struct Read {
    /// The status as the press read it.
    here: Vec<StatusItem>,
    staging: Staging,
    /// The merge of the entry onto the index with the work staged.
    reading: Forecast,
    lifted: Lifted,
}

/// Everything [`apply_entry`] reads before it writes, or the refusal it
/// reads — nothing written either way.
async fn read_apply(
    exec: &GitExecutor,
    repo: &RepoInfo,
    oid: Oid,
    cancel: &CancellationToken,
) -> Result<Read, GitError> {
    let here = status::load(exec, &repo.workdir, cancel).await?;
    let unmerged: Vec<String> = here
        .items
        .iter()
        .filter(|item| matches!(item, StatusItem::Unmerged { .. }))
        .map(|item| item.path().to_string())
        .collect();
    if !unmerged.is_empty() {
        return Err(report::stash_over_conflicts(&unmerged));
    }
    let held = index_tree(exec, repo, cancel).await?;
    let first = apply_forecast::forecast(exec, &repo.workdir, oid, held, cancel).await?;
    let staging =
        Staging::read(exec, repo, held, carried_under(&here.items, &first), cancel).await?;
    let reading = if staging.carried.is_empty() {
        first
    } else {
        apply_forecast::forecast(exec, &repo.workdir, oid, staging.onto, cancel).await?
    };
    let deleted = apply_forecast::deleted_under(&here.items, &reading);
    if !deleted.is_empty() {
        return Err(report::stash_over_work(&deleted));
    }
    let worked: HashSet<&str> = here
        .items
        .iter()
        .filter_map(|item| match item {
            StatusItem::Tracked { path, .. } => Some(path.as_str()),
            _ => None,
        })
        .collect();
    let over = over_work(&reading.conflicted(), &worked);
    if !over.is_empty() {
        return Err(report::stash_over_work(&over));
    }
    let lifted = match apply_forecast::lift(exec, repo, oid, staging.onto, &reading, cancel).await?
    {
        Lift::Apart(lifted) => lifted,
        Lift::OverIgnored(paths) => return Err(report::stash_over_ignored(&paths)),
    };
    // git would turn the whole apply down over anything standing there.
    let standing: Vec<String> = lifted
        .through_git
        .iter()
        .filter(|path| !discards::lies_free(&repo.workdir, path))
        .map(|path| String::from_utf8_lossy(path).into_owned())
        .collect();
    if !standing.is_empty() {
        return Err(report::stash_over_work(&standing));
    }
    Ok(Read {
        here: here.items,
        staging,
        reading,
        lifted,
    })
}

/// The work an apply stages for itself ([`apply_entry`]): the files
/// `carried`, read staged onto the index in an index of its own before
/// anything is written. The records are `ls-files --stage` lines
/// (`apply_forecast::records_at`).
struct Staging {
    carried: Vec<String>,
    /// The index's tree with the work staged — the index's own where none
    /// is.
    onto: Oid,
    /// Each file's entry with its work staged.
    staged: Vec<Vec<u8>>,
    /// Each file's entry before.
    before: Vec<Vec<u8>>,
}

impl Staging {
    async fn read(
        exec: &GitExecutor,
        repo: &RepoInfo,
        held: Oid,
        carried: Vec<String>,
        cancel: &CancellationToken,
    ) -> Result<Self, GitError> {
        if carried.is_empty() {
            return Ok(Self {
                carried,
                onto: held,
                staged: Vec::new(),
                before: Vec::new(),
            });
        }
        let read =
            discards::staged_onto(exec, &repo.workdir, &repo.git_dir, held, &carried, cancel)
                .await?;
        Ok(Self {
            carried,
            onto: read.tree,
            staged: read.staged,
            before: read.before,
        })
    }

    /// The staged entries put in the worktree's index, in one run: on a
    /// failure — another git's lock — none went in, and there is nothing
    /// to take back.
    async fn put(
        &self,
        exec: &GitExecutor,
        repo: &RepoInfo,
        cancel: &CancellationToken,
    ) -> Result<(), GitError> {
        apply_forecast::put_records(exec, &repo.workdir, &self.staged, cancel).await
    }

    /// The stage of `paths` taken back where it is still the apply's own:
    /// each whose index entry is the one [`Self::put`] put there, or the
    /// apply's own merge of it (`merged`, stage-0 records), goes back to
    /// what it was, and one another git changed since stays as that git
    /// left it. Read and put back in a run each.
    async fn take_back(
        &self,
        exec: &GitExecutor,
        repo: &RepoInfo,
        paths: &[String],
        merged: &[Vec<u8>],
        cancel: &CancellationToken,
    ) -> Result<(), GitError> {
        let wanted: Vec<Vec<u8>> = paths.iter().map(|path| path.as_bytes().to_vec()).collect();
        let now = apply_forecast::records_at(exec, &repo.workdir, &wanted, cancel).await?;
        let back: Vec<Vec<u8>> = wanted
            .iter()
            .filter(|path| {
                let at = |record: &&Vec<u8>| apply_forecast::record_path(record) == path.as_slice();
                let here: Vec<&Vec<u8>> = now.iter().filter(at).collect();
                let mut ours = self
                    .staged
                    .iter()
                    .filter(at)
                    .chain(merged.iter().filter(at));
                matches!(here.as_slice(), [one] if ours.any(|record| record == *one))
            })
            .filter_map(|path| {
                self.before
                    .iter()
                    .find(|record| apply_forecast::record_path(record) == path.as_slice())
                    .cloned()
            })
            .collect();
        apply_forecast::put_records(exec, &repo.workdir, &back, cancel).await
    }

    /// A way out after [`Self::put`] and before git's apply wrote anything:
    /// the stage taken back, and `error` the answer — or, where git would
    /// not take it back, that told ([`report::stash_staged_unapplied`]),
    /// `error` in the log.
    async fn taken_back(
        &self,
        exec: &GitExecutor,
        repo: &RepoInfo,
        error: GitError,
        cancel: &CancellationToken,
    ) -> GitError {
        match self.take_back(exec, repo, &self.carried, &[], cancel).await {
            Ok(()) => error,
            Err(failed) => {
                tracing::warn!(%error, "a stash entry's apply, given up before git applied it");
                report::stash_staged_unapplied(&self.carried, failed)
            }
        }
    }
}

/// The paths among `conflicted` that held work here (`worked`).
fn over_work(conflicted: &[String], worked: &HashSet<&str>) -> Vec<String> {
    conflicted
        .iter()
        .filter(|path| worked.contains(path.as_str()))
        .cloned()
        .collect()
}

/// The files the merge read onto the index as it stands (`reading`) writes
/// that hold unstaged work here and nothing staged — staged and unstaged
/// again around the apply, with nothing of the index to lose. A partly
/// staged file, and one added with intent, are git's to turn down; a
/// deletion is never staged ([`apply_entry`]).
fn carried_under(items: &[StatusItem], reading: &Forecast) -> Vec<String> {
    items
        .iter()
        .filter_map(|item| match item {
            StatusItem::Tracked {
                staged: '.',
                unstaged,
                path,
                orig_path: None,
            } if !matches!(unstaged, '.' | 'A' | 'D') && reading.touches(path) => {
                Some(path.clone())
            }
            _ => None,
        })
        .collect()
}

/// The files here git turns an apply down over, as the status `items` read
/// before it: a file added with intent (`git add -N`: nothing staged, an
/// unstaged add) wherever it stands — git turns the apply down over any
/// (`merge-ort-wrappers.c` `unclean`) —, and where the merge writes a file,
/// one staged in part or renamed with unstaged work on it. Read here, never
/// off git's words, which list the first kind joined by spaces a name may
/// hold; none where git's reason was another.
fn in_the_way(items: &[StatusItem], reading: &Forecast) -> Vec<String> {
    items
        .iter()
        .filter_map(|item| match item {
            StatusItem::Tracked {
                staged: '.',
                unstaged: 'A',
                path,
                ..
            } => Some(path),
            StatusItem::Tracked {
                staged,
                unstaged,
                path,
                orig_path,
            } if *unstaged != '.'
                && (*staged != '.' || orig_path.is_some())
                && reading.touches(path) =>
            {
                Some(path)
            }
            _ => None,
        })
        .cloned()
        .collect()
}

/// The entry's untracked files (the tree `tree`) written where they find
/// their place free once the tracked part landed ([`placing`]); a file made
/// in one's place since is git's to turn down, and the entry half applied
/// ([`report::stash_half_applied`]).
async fn put_untracked(
    exec: &GitExecutor,
    repo: &RepoInfo,
    tree: Oid,
    cancel: &CancellationToken,
) -> Result<Placed, GitError> {
    let placed = placing(exec, repo, tree, cancel).await?;
    let skipped: Vec<Vec<u8>> = placed.left.iter().chain(&placed.there).cloned().collect();
    discards::put_untracked(exec, &repo.workdir, &repo.git_dir, &tree, &skipped, cancel)
        .await
        .map_err(report::stash_half_applied)?;
    Ok(placed)
}

/// What a pop of `entry` put back of its untracked files, read off the tree
/// it left ([`placing`]; `stash_round::pop_left`).
pub(super) struct UntrackedBack {
    /// One of them stands untracked as the entry holds it: the pop wrote
    /// it, the stash having emptied the tree of untracked files.
    pub(super) any: bool,
    /// Every one stands where it goes as the entry holds it — so where it
    /// keeps none.
    pub(super) all: bool,
}

/// [`UntrackedBack`] of a pop of `entry`, `untracked` the untracked files
/// standing here as git spells them.
pub(super) async fn untracked_back(
    exec: &GitExecutor,
    repo: &RepoInfo,
    entry: Oid,
    untracked: &HashSet<&str>,
    cancel: &CancellationToken,
) -> Result<UntrackedBack, GitError> {
    let Some(tree) = discards::untracked_of(exec, &repo.workdir, entry, cancel).await? else {
        return Ok(UntrackedBack {
            any: false,
            all: true,
        });
    };
    let placed = placing(exec, repo, tree, cancel).await?;
    Ok(UntrackedBack {
        any: placed
            .there
            .iter()
            .any(|path| untracked.contains(String::from_utf8_lossy(path).as_ref())),
        all: placed.put.is_empty() && placed.left.is_empty(),
    })
}

/// Where the entry's untracked files find their place once the tracked
/// part landed ([`placing`]), as git spells their paths.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Placed {
    /// Free: written.
    put: Vec<Vec<u8>>,
    /// A file of other content, or anything else in the way: left as it is,
    /// and the entry keeps its own.
    left: Vec<Vec<u8>>,
    /// A file of the same content: in place already.
    there: Vec<Vec<u8>>,
}

/// The entry's untracked files (the tree `untracked`) placed against the
/// working tree as the tracked part left it: free, taken, or holding the
/// same file — read by `hash-object` as git reads a file for its index, so
/// a filter's or line endings' difference is no difference. A read that
/// fails leaves those files out, and so does a name its line-a-path input
/// reads as another: a newline in it, a `"` opening it (C-unquoted), a
/// carriage return ending it (dropped).
async fn placing(
    exec: &GitExecutor,
    repo: &RepoInfo,
    untracked: Oid,
    cancel: &CancellationToken,
) -> Result<Placed, GitError> {
    let cmd = GitCommand::new()
        .cwd(&repo.workdir)
        .args(["ls-tree", "-r", "-z", "--end-of-options"])
        .arg(untracked.to_hex());
    let listed = exec.run(cmd, cancel).await?;
    let mut placed = Placed::default();
    // A plain file standing at an entry's plain file, and that one's blob.
    let mut alike: Vec<(Vec<u8>, String)> = Vec::new();
    for line in listed.stdout.split(|b| *b == 0).filter(|l| !l.is_empty()) {
        let Some(tab) = line.iter().position(|b| *b == b'\t') else {
            continue;
        };
        let (head, path) = (&line[..tab], &line[tab + 1..]);
        let mut fields = head.split(|b| *b == b' ');
        let (mode, blob) = (fields.next(), fields.nth(1));
        let plain = mode == Some(b"100644".as_slice()) || mode == Some(b"100755".as_slice());
        match finds(path, |at| standing(&repo.workdir, at)) {
            Finds::Free => placed.put.push(path.to_vec()),
            Finds::File if plain && as_one_line(path) => match blob {
                Some(blob) => {
                    alike.push((path.to_vec(), String::from_utf8_lossy(blob).into_owned()))
                }
                None => placed.left.push(path.to_vec()),
            },
            Finds::File | Finds::Taken => placed.left.push(path.to_vec()),
        }
    }
    if alike.is_empty() {
        return Ok(placed);
    }
    let names: Vec<u8> = alike
        .iter()
        .flat_map(|(path, _)| path.iter().copied().chain(*b"\n"))
        .collect();
    let cmd = GitCommand::new()
        .cwd(&repo.workdir)
        .args(["hash-object", "--stdin-paths"])
        .input(names);
    let hashed = match exec.run(cmd, cancel).await {
        Ok(out) => out.stdout,
        Err(error) => {
            tracing::warn!(%error, "the files standing where a stash entry's untracked ones go");
            Vec::new()
        }
    };
    let mut hashes = hashed.split(|b| *b == b'\n');
    for (path, blob) in alike {
        let same = hashes
            .next()
            .is_some_and(|got| String::from_utf8_lossy(got).trim() == blob);
        if same {
            placed.there.push(path);
        } else {
            placed.left.push(path);
        }
    }
    Ok(placed)
}

/// What stands at a path in the working tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stands {
    Nothing,
    Folder,
    /// A plain file.
    File,
    /// A link, or what cannot be read — which nothing is written over
    /// either.
    Other,
}

fn standing(root: &Path, path: &[u8]) -> Stands {
    let Some(at) = os_path(root, path) else {
        return Stands::Other;
    };
    match std::fs::symlink_metadata(&at) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Stands::Nothing,
        Ok(meta) if meta.is_dir() => Stands::Folder,
        Ok(meta) if meta.is_file() => Stands::File,
        _ => Stands::Other,
    }
}

/// Whether `hash-object --stdin-paths` reads `path` as itself: a line, not
/// C-unquoted (one opening with `"`), its last byte kept (a carriage return
/// is dropped) — measured on 2.55.
fn as_one_line(path: &[u8]) -> bool {
    !path.contains(&b'\n') && !path.starts_with(b"\"") && !path.ends_with(b"\r")
}

/// `path` (git's spelling, `/`-separated) under `root`, as the system names
/// it; `None` for a name it cannot hold.
fn os_path(root: &Path, path: &[u8]) -> Option<std::path::PathBuf> {
    let mut at = root.to_path_buf();
    for part in path.split(|b| *b == b'/') {
        at.push(discards::os_part(part)?);
    }
    Some(at)
}

/// What an untracked file finds at its `path` ([`finds`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Finds {
    /// Nothing, under folders or nothing.
    Free,
    /// A plain file at the path itself, under folders.
    File,
    /// A folder at the path, or anything else at it or where one of its
    /// folders goes.
    Taken,
}

/// What an untracked file finds at `path`, each of its folders and then the
/// path itself as it stands `now`.
fn finds(path: &[u8], now: impl Fn(&[u8]) -> Stands) -> Finds {
    let mut end = 0;
    loop {
        let cut = path[end..]
            .iter()
            .position(|b| *b == b'/')
            .map(|at| end + at);
        let at = &path[..cut.unwrap_or(path.len())];
        match (now(at), cut) {
            (Stands::Nothing, _) => return Finds::Free,
            (Stands::Folder, Some(cut)) => end = cut + 1,
            (Stands::File, None) => return Finds::File,
            (Stands::Folder | Stands::Other, None) | (Stands::File | Stands::Other, Some(_)) => {
                return Finds::Taken;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk(files: &'static [&'static str]) -> impl Fn(&[u8]) -> Stands {
        move |at| {
            let at = std::str::from_utf8(at).unwrap();
            if files.contains(&at) {
                Stands::File
            } else if files.iter().any(|f| f.starts_with(&format!("{at}/"))) {
                Stands::Folder
            } else {
                Stands::Nothing
            }
        }
    }

    #[test]
    fn a_file_at_the_path_is_one_to_compare() {
        assert_eq!(finds(b"u.txt", disk(&["u.txt"])), Finds::File);
        assert_eq!(finds(b"d/u.txt", disk(&["d/u.txt"])), Finds::File);
    }

    #[test]
    fn a_folder_at_the_path_or_a_file_at_one_of_its_folders_takes_it() {
        assert_eq!(finds(b"d", disk(&["d/x"])), Finds::Taken);
        assert_eq!(finds(b"d/u.txt", disk(&["d"])), Finds::Taken);
        assert_eq!(finds(b"d/e/u.txt", disk(&["d/e"])), Finds::Taken);
        assert_eq!(finds(b"u.txt", |_| Stands::Other), Finds::Taken);
    }

    #[test]
    fn nothing_under_standing_folders_is_free() {
        assert_eq!(finds(b"u.txt", disk(&[])), Finds::Free);
        assert_eq!(finds(b"d/u.txt", disk(&["d/x"])), Finds::Free);
        assert_eq!(finds(b"d/e/u.txt", disk(&["d/x"])), Finds::Free);
    }
}
