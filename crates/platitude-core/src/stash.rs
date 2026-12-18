//! Stash listing and stash operations.
//!
//! **An entry is acted on by its commit, never by its number**: the
//! numbering (`stash@{0}`) shifts under every push and drop — the writes
//! queued ahead, another worktree's (`refs/stash` is shared by every
//! worktree), another program's —, so a number read off a listing can name
//! another entry by the time git acts. git takes a commit for an apply;
//! a drop takes a place in the list, which [`place`] names so git finds
//! the entry itself as it removes it, and a pop is the two in turn
//! ([`pop`]).

use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::oid::Oid;
use crate::process::{GitCommand, GitExecutor};

mod rename;

pub use rename::rename;

/// `--format=` for `stash list`: selector, commit, committer time,
/// subject, parents, and the `Stands-on:` trailer a discard's copy put in
/// the stash carries (`discards::copy`). `-z` NUL-terminates records
/// (stash list forwards options to `git log`).
pub const STASH_FORMAT_ARG: &str =
    "--format=%gd%x00%H%x00%ct%x00%gs%x00%P%x00%(trailers:key=Stands-on,valueonly,separator=%x20)";

const STASH_FIELDS: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StashEntry {
    /// Reflog selector (`stash@{0}`): where the entry stood as listed. Never
    /// what a write names it by — every entry put on or taken off above it
    /// moves it; a write names the entry by `oid` ([`place`]).
    pub name: String,
    pub oid: Oid,
    /// Committer time (unix seconds).
    pub time: i64,
    /// Reflog subject (`WIP on main: ...` or the custom message).
    pub message: String,
    /// Where it draws when its base is a commit a discard's copy made for
    /// it; `None` for a stash git made.
    pub stands: Option<crate::discards::Stands>,
}

/// What the worktree lets a stash do. Every refusal is git's own, shown
/// before the press (the toolbar's words: `BandStashButton`; a file row's
/// reason: [`crate::menu::lines`] on [`crate::menu::On::Files`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StashStanding {
    /// No commit yet ("You do not have the initial commit yet"): git
    /// refuses however dirty the tree is.
    Unborn,
    /// A file is unmerged ("needs merge"). git then turns every push down
    /// whole, one naming only paths in no conflict included (`error: could
    /// not write index` / `<path>: needs merge`, exit 1, nothing set aside —
    /// measured on 2.51), so a conflict anywhere in the tree is the answer
    /// for a stash of chosen paths too. Told by unmerged paths, not by an
    /// operation standing: settled, a stash goes through mid-operation.
    Conflicts,
    /// Nothing uncommitted to set aside.
    Clean,
    /// The push puts a pending file needing Git LFS where git cannot run
    /// it, its filter required, through the filter (`lfs::Press::Stash`).
    /// One it cleans — untracked included — turns it down whole (`clean
    /// filter 'lfs' failed` / `Cannot save the current worktree state`,
    /// exit 1, nothing set aside); one it puts HEAD's content back over
    /// fails after the entry is made, the file left deleted (`smudge filter
    /// lfs failed`) — both measured on 2.55.
    LfsStuck,
    /// Anything staged, unstaged or untracked; git takes all three.
    Ready,
}

impl StashStanding {
    /// The word the UI branches on (the toolbar's stash button).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unborn => "unborn",
            Self::Conflicts => "conflicts",
            Self::Clean => "clean",
            Self::LfsStuck => "lfs-stuck",
            Self::Ready => "ready",
        }
    }

    /// The standing [`Self::as_str`] words; `None` for any other word — the
    /// empty one a tree not read yet carries.
    pub fn from_word(word: &str) -> Option<Self> {
        [
            Self::Unborn,
            Self::Conflicts,
            Self::Clean,
            Self::LfsStuck,
            Self::Ready,
        ]
        .into_iter()
        .find(|standing| standing.as_str() == word)
    }
}

/// The standing, off a status already in hand (no git runs).
/// `head_missing`: no commit yet (`WorktreeStatus::branch_oid` is `None`);
/// `lfs_stuck`: the push meets a pending file needing Git LFS where git
/// cannot run it ([`StashStanding::LfsStuck`]).
/// The one place a stash's availability is decided: the band's
/// `BandStashButton.mode` reads it, and the menu type greys a file row's
/// `stash` off it (`menu::stash_why`, which the button's tip says too).
pub fn standing(
    head_missing: bool,
    counts: &crate::status::Counts,
    lfs_stuck: bool,
) -> StashStanding {
    if head_missing {
        return StashStanding::Unborn;
    }
    if counts.conflicted > 0 {
        return StashStanding::Conflicts;
    }
    if counts.staged + counts.unstaged + counts.untracked == 0 {
        return StashStanding::Clean;
    }
    if lfs_stuck {
        return StashStanding::LfsStuck;
    }
    StashStanding::Ready
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("malformed stash list output")]
pub struct StashParseError;

/// Parses `stash list` output produced with [`STASH_FORMAT_ARG`] + `-z`.
pub fn parse_stashes(bytes: &[u8]) -> Result<Vec<StashEntry>, StashParseError> {
    let tokens: Vec<&[u8]> = bytes.split(|b| *b == 0).collect();
    // The empty token after the final NUL (the only one, for no output).
    let tokens = match tokens.split_last() {
        Some((last, rest)) if last.iter().all(|b| b.is_ascii_whitespace()) => rest,
        _ => &tokens[..],
    };
    if tokens.is_empty() {
        return Ok(Vec::new());
    }
    if tokens.len() % STASH_FIELDS != 0 {
        return Err(StashParseError);
    }
    let mut out = Vec::with_capacity(tokens.len() / STASH_FIELDS);
    for record in tokens.as_chunks::<STASH_FIELDS>().0 {
        let name = String::from_utf8_lossy(record[0]).into_owned();
        let oid = Oid::from_hex(record[1]).map_err(|_| StashParseError)?;
        let time = std::str::from_utf8(record[2])
            .map_err(|_| StashParseError)?
            .trim()
            .parse()
            .map_err(|_| StashParseError)?;
        let message = String::from_utf8_lossy(record[3]).into_owned();
        let parents: Vec<Oid> = String::from_utf8_lossy(record[4])
            .split(' ')
            .filter_map(|hex| Oid::from_hex_str(hex).ok())
            .collect();
        let stands = crate::discards::Stands::of(&parents, &String::from_utf8_lossy(record[5]));
        out.push(StashEntry {
            name,
            oid,
            time,
            message,
            stands,
        });
    }
    Ok(out)
}

/// `--format=` for the listing [`place`] reads, with `-z` and
/// `--date=unix`: the reflog selector — `stash@{<its reflog time>}` under
/// that date format —, the commit and the reflog subject.
const PLACE_FORMAT_ARG: &str = "--format=%gd%x00%H%x00%gs";

const PLACE_FIELDS: usize = 3;

/// A stash entry found in the list as a write runs ([`place`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub oid: Oid,
    /// The reflog subject, as [`StashEntry::message`].
    pub message: String,
    /// What `stash drop` is given for it ([`place`]).
    name: String,
}

/// One record of the [`PLACE_FORMAT_ARG`] listing.
struct Listed {
    /// Reflog time, unix seconds.
    time: i64,
    oid: Oid,
    message: String,
}

/// Finds the entry `oid` in the list as it stands now — read as a write
/// runs, past the writes queued ahead of it. One no longer listed is
/// refused as [`crate::report::stash_gone`].
///
/// git removes an entry by its place in the list alone (`stash drop`, and
/// the drop in `stash pop`), working the place out again inside its own
/// run as it removes it. A number names whatever stands there by then;
/// **the entry is named by its reflog time**, which no entry put on or
/// taken off elsewhere meanwhile moves: `stash@{<its second + 1>}` is
/// removed as the newest entry older than that (v2.43.0 reflog.c
/// `reflog_delete` counts the entries with `timestamp < date` and prunes
/// the entry at that count from the oldest; measured on 2.55, files and
/// reftable alike — `stash_integration::a_drop_takes_its_entry_whatever_moved_on_the_list_since`). Where
/// another entry newer than it shares its second, or an older one is later
/// (a clock set back), its time does not single it out, and its number off
/// this listing names it — the one case a change made elsewhere between
/// this listing and git's own can move. So does the entry itself taken off
/// elsewhere in that instant: the time then names the one below it, as any
/// place does. Both cases stay — user decision, ask before changing: git
/// takes no commit for a drop (one is refused as "not a stash reference"),
/// and each needs another program at the stash within that instant.
pub async fn place(
    executor: &GitExecutor,
    workdir: &Path,
    oid: Oid,
    cancel: &CancellationToken,
) -> Result<Placed, GitError> {
    find(executor, workdir, oid, cancel)
        .await?
        .ok_or_else(|| crate::report::stash_gone(&oid.to_hex()))
}

/// [`place`], `None` for an entry no longer listed.
async fn find(
    executor: &GitExecutor,
    workdir: &Path,
    oid: Oid,
    cancel: &CancellationToken,
) -> Result<Option<Placed>, GitError> {
    let cmd = GitCommand::new().cwd(workdir).args([
        "stash",
        "list",
        "-z",
        "--date=unix",
        PLACE_FORMAT_ARG,
    ]);
    let out = executor.run(cmd, cancel).await?;
    let listed = parse_placed(&out.stdout).map_err(|e| GitError::UnexpectedOutput {
        command: "git stash list".to_string(),
        message: e.to_string(),
    })?;
    Ok(listed
        .iter()
        .position(|entry| entry.oid == oid)
        .map(|at| Placed {
            oid,
            message: listed[at].message.clone(),
            name: name_at(&listed, at),
        }))
}

/// The name `stash drop` removes the entry at `at` by ([`place`]): its
/// reflog time plus a second where every newer entry is later and every
/// older one is not, its number otherwise.
fn name_at(listed: &[Listed], at: usize) -> String {
    let time = listed[at].time;
    let newer_later = listed[..at].iter().all(|entry| entry.time > time);
    let older_not_later = listed[at + 1..].iter().all(|entry| entry.time <= time);
    if newer_later && older_not_later {
        format!("stash@{{{}}}", utc_date(time + 1))
    } else {
        format!("stash@{{{at}}}")
    }
}

/// `secs` as `YYYY-MM-DD HH:MM:SS +0000`, a date git reads exactly
/// (`--date=iso`'s form).
fn utc_date(secs: i64) -> String {
    let (days, of_day) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days since 1970-01-01 to a civil date (Howard Hinnant's
    // `civil_from_days`).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} +0000",
        of_day / 3_600,
        of_day % 3_600 / 60,
        of_day % 60
    )
}

/// Parses `stash list -z --date=unix` output produced with
/// [`PLACE_FORMAT_ARG`].
fn parse_placed(bytes: &[u8]) -> Result<Vec<Listed>, StashParseError> {
    let tokens: Vec<&[u8]> = bytes.split(|b| *b == 0).collect();
    let tokens = match tokens.split_last() {
        Some((last, rest)) if last.iter().all(|b| b.is_ascii_whitespace()) => rest,
        _ => &tokens[..],
    };
    if tokens.len() % PLACE_FIELDS != 0 {
        return Err(StashParseError);
    }
    tokens
        .as_chunks::<PLACE_FIELDS>()
        .0
        .iter()
        .map(|[selector, oid, message]| {
            let selector = std::str::from_utf8(selector).map_err(|_| StashParseError)?;
            let time = selector
                .trim()
                .strip_prefix("stash@{")
                .and_then(|rest| rest.strip_suffix('}'))
                .and_then(|secs| secs.parse().ok())
                .ok_or(StashParseError)?;
            Ok(Listed {
                time,
                oid: Oid::from_hex(oid).map_err(|_| StashParseError)?,
                message: String::from_utf8_lossy(message).into_owned(),
            })
        })
        .collect()
}

pub async fn load(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Vec<StashEntry>, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["stash", "list", "-z", STASH_FORMAT_ARG]);
    let out = executor.run(cmd, cancel).await?;
    parse_stashes(&out.stdout).map_err(|e| GitError::UnexpectedOutput {
        command: "git stash list".to_string(),
        message: e.to_string(),
    })
}

/// The forms of `stash push`. The app's presses all take the untracked
/// files in as added ones and pass no options from QML
/// (`RepoTab::stash_push`); `keep_index` (`--keep-index`) and
/// `staged_only` (`--staged`) live here only, netted by
/// `stash_integration`. `--staged` with a file changed in both the index
/// and the tree makes the entry and then fails to take it out of the
/// tree, so a UI offering it needs a way to turn that case down first.
/// `keep_index` with [`Untracked::Added`] leaves the files it added staged
/// after the push: `--keep-index` keeps the index as it was pushed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PushOptions {
    pub untracked: Untracked,
    pub keep_index: bool,
    pub staged_only: bool,
}

/// What a [`push`] does with the untracked files.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Untracked {
    /// Left in the tree, as git leaves them.
    #[default]
    Left,
    /// `--include-untracked`: kept in a third parent, which `git stash show`
    /// and the tools that read an entry as a commit leave out unless asked.
    /// Its pop puts them back untracked.
    Apart,
    /// Added to the index first, so the entry holds them as it holds a new
    /// file staged — in its own tree, where every tool reads them (user
    /// decision — ask before changing). The entry does not tell them from
    /// new files staged; the apply puts both back untracked
    /// (`session::stash_landing`). A folder that is a repository of its
    /// own stays as it is, as `--include-untracked` leaves one.
    Added,
}

/// `git stash push --include-untracked` of the whole tree, its commits made
/// under the mark `mark` — committed by `Platitude GG <mark>` — which tells
/// the entry it made from any other git made, whatever that one holds or
/// stands on ([`marked`]; `session::stash_round`).
pub async fn push_marked(
    executor: &GitExecutor,
    workdir: &Path,
    mark: &str,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["stash", "push", "--include-untracked"])
        .env("GIT_COMMITTER_NAME", "Platitude GG")
        .env("GIT_COMMITTER_EMAIL", mark);
    executor.run(cmd, cancel).await.map(|_| ())
}

/// The entries the stash list holds whose commit was made under `mark`
/// ([`push_marked`]), newest first.
pub async fn marked(
    executor: &GitExecutor,
    workdir: &Path,
    mark: &str,
    cancel: &CancellationToken,
) -> Result<Vec<Oid>, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["stash", "list", "-z", "--format=%H%x00%ce"]);
    let out = executor.run(cmd, cancel).await?;
    let fields: Vec<&[u8]> = out.stdout.split(|b| *b == 0).collect();
    let mut entries = Vec::new();
    for pair in fields.chunks(2) {
        if let [hash, committer] = pair
            && *committer == mark.as_bytes()
        {
            let oid = Oid::from_hex(hash).map_err(|_| GitError::UnexpectedOutput {
                command: "git stash list".to_string(),
                message: "not a commit".to_string(),
            })?;
            entries.push(oid);
        }
    }
    Ok(entries)
}

pub async fn push(
    executor: &GitExecutor,
    workdir: &Path,
    message: &str,
    options: PushOptions,
    paths: &[String],
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let added = match options.untracked {
        Untracked::Added => add_untracked(executor, workdir, paths, cancel).await?,
        Untracked::Left | Untracked::Apart => Vec::new(),
    };
    let mut cmd = GitCommand::new().cwd(workdir).args(["stash", "push"]);
    if options.untracked == Untracked::Apart {
        cmd = cmd.arg("--include-untracked");
    }
    if options.keep_index {
        cmd = cmd.arg("--keep-index");
    }
    if options.staged_only {
        cmd = cmd.arg("--staged");
    }
    if !message.trim().is_empty() {
        cmd = cmd.args(["--message", message]);
    }
    if !paths.is_empty() {
        cmd = cmd
            .arg("--")
            .args(paths.iter().map(|p| crate::process::literal_pathspec(p)));
    }
    let pushed = executor.run(cmd, cancel).await.map(|_| ());
    if pushed.is_err() && !added.is_empty() {
        let forget = GitCommand::new()
            .cwd(workdir)
            .args(["update-index", "--force-remove", "-z", "--stdin"])
            .input(added);
        if let Err(error) = executor.run(forget, cancel).await {
            tracing::warn!(%error, "the untracked files added for a stash, untracked again");
        }
    }
    pushed
}

/// The untracked files of `workdir` — of `paths` alone where they name any
/// — added to the index for [`Untracked::Added`], answering their names
/// as the input that takes them off again (NUL-ended). Read and added by
/// name, each exactly as git spells it, so no pathspec reads into one and
/// no command line runs out over many; a repository of its own in a
/// folder is listed as the folder (`dir/`), which `update-index` passes
/// over ("Ignoring path"), as `--include-untracked` does. A file is among
/// `paths` as the push's literal pathspecs take it ([`within`]).
///
/// **Nothing is added where one of them is staged for deletion** — still
/// standing, untracked (`git rm --cached`): its add would take the deletion
/// back, or make it a change, so the push is turned down with the index as
/// it was ([`crate::report::stash_deletion_untracked`]; user decision — ask
/// before changing).
async fn add_untracked(
    executor: &GitExecutor,
    workdir: &Path,
    paths: &[String],
    cancel: &CancellationToken,
) -> Result<Vec<u8>, GitError> {
    let cmd =
        GitCommand::new()
            .cwd(workdir)
            .args(["ls-files", "-z", "--others", "--exclude-standard"]);
    let out = executor.run(cmd, cancel).await?;
    let untracked: Vec<&[u8]> = out
        .stdout
        .split(|b| *b == 0)
        .filter(|name| !name.is_empty() && !name.ends_with(b"/"))
        .filter(|name| paths.is_empty() || paths.iter().any(|p| within(name, p)))
        .collect();
    if untracked.is_empty() {
        return Ok(Vec::new());
    }
    let deleted = staged_deletions(executor, workdir, cancel).await?;
    let both: Vec<String> = untracked
        .iter()
        .filter(|name| deleted.contains(**name))
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect();
    if !both.is_empty() {
        return Err(crate::report::stash_deletion_untracked(&both));
    }
    let names: Vec<u8> = untracked
        .iter()
        .flat_map(|name| name.iter().copied().chain([0]))
        .collect();
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["update-index", "--add", "-z", "--stdin"])
        .input(names.clone());
    executor.run(cmd, cancel).await?;
    Ok(names)
}

/// The files the index has deleted against HEAD — staged for deletion —, as
/// git spells them; none on a branch with no commit yet.
async fn staged_deletions(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<std::collections::HashSet<Vec<u8>>, GitError> {
    let cmd = GitCommand::new().cwd(workdir).args([
        "diff",
        "--cached",
        "--no-renames",
        "--name-only",
        "--diff-filter=D",
        "-z",
    ]);
    let out = executor.run(cmd, cancel).await?;
    Ok(out
        .stdout
        .split(|b| *b == 0)
        .filter(|name| !name.is_empty())
        .map(<[u8]>::to_vec)
        .collect())
}

/// Whether the file `name` is what the literal pathspec `path` names: the
/// path itself, or a file in the folder it is — the empty path the whole
/// tree, as git reads `:(literal)` with nothing after it.
fn within(name: &[u8], path: &str) -> bool {
    let path = path.trim_end_matches('/').as_bytes();
    path.is_empty()
        || name == path
        || (name.starts_with(path) && name.get(path.len()) == Some(&b'/'))
}

/// `git stash pop`, of the entry `oid`: [`apply`], then the entry dropped
/// where it stands by then ([`place`], [`drop`]) — what git's own pop does
/// in one run (builtin/stash.c `pop_stash`: the apply, and the drop only
/// where that went through), with the entry named so no change made to the
/// list meanwhile moves it. An entry taken off the list elsewhere by then
/// leaves nothing to drop.
///
/// Fails as the apply does, the entry kept — a conflicted restore among
/// them, as git keeps it ([`apply`] on the exit code).
pub async fn pop(
    executor: &GitExecutor,
    workdir: &Path,
    oid: Oid,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    apply(executor, workdir, oid, cancel).await?;
    drop_if_listed(executor, workdir, oid, cancel).await
}

/// [`pop`] with `--index`: restores the entry *and* the split between what
/// was staged in it and what was not. On a conflict git gives up on the
/// index part ("Index was not unstashed") and leaves the markers; the entry
/// is kept, which is the way back.
pub async fn pop_with_index(
    executor: &GitExecutor,
    workdir: &Path,
    oid: Oid,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .answers_by_code(1)
        .args(["stash", "apply", "--index"])
        .arg(oid.to_hex());
    executor.run(cmd, cancel).await?;
    drop_if_listed(executor, workdir, oid, cancel).await
}

/// The drop that ends a [`pop`], and the session's pop of an entry applied
/// apart (`session::writes::StashWrite::Pop`): nothing to do where the
/// entry has left the list since.
pub async fn drop_if_listed(
    executor: &GitExecutor,
    workdir: &Path,
    oid: Oid,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    match find(executor, workdir, oid, cancel).await? {
        Some(placed) => drop(executor, workdir, &placed, cancel).await,
        None => Ok(()),
    }
}

/// `git stash apply <commit>`: restores the entry `oid` and keeps it. git
/// takes any commit shaped as a stash for an apply (builtin/stash.c
/// `apply_stash` asks no stash reference of it, unlike `pop_stash` and
/// `drop_stash`), so the entry is named by itself, wherever it stands.
/// What was staged in it lands unstaged — `--no-index` holds that against
/// `stash.index` (a key since 2.52; the option is the minimum's too).
///
/// An entry's untracked files are git's to write after the rest, even where
/// it turned the rest down — and the rest stays in where a file here turns
/// them down —, and a file it adds git turns the whole apply down over where
/// a file stands, or writes over an ignored one: the session's apply and pop
/// of an entry hand this the entry without its new files and write them
/// after it landed (`session::stash_landing`).
///
/// Answers by code: exit 1 covers both a conflicted restore and, up to
/// 2.55, a no-op (from 2.56 git turns down with 128 and keeps 1 for a
/// conflict), so the caller weighs any non-zero end against the index and
/// the tree, and the write it belongs to says whether it failed.
///
/// No caller reads the value, only zero or not, so where a write lands does
/// not move with the version (git `786fc39046`): `session::writes::StashWrite::Pop`
/// and apply, `stash_round::pop_back_split_first` and `carried_apply` weigh
/// a non-zero end against the index and the tree (`stash_round::landing_on`,
/// `pop_left`), `build`'s `stash::pop(…)?`
/// fails as it is, `stash_round::pop_back_after_failure` only logs it. Only
/// the command log's row moves: up to 2.55 a refusal is an answer's row
/// (`carried_apply` alone fails it on the refusal's words,
/// `except_when_it_says`), from 2.56 a failed one.
pub async fn apply(
    executor: &GitExecutor,
    workdir: &Path,
    oid: Oid,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .answers_by_code(1)
        .args(["stash", "apply", "--no-index"])
        .arg(oid.to_hex());
    executor.run(cmd, cancel).await.map(|_| ())
}

/// Whether a string can be a stash's label. The reflog subject is free
/// text, so the only rules are the reflog's: one line (no control
/// characters), not blank.
pub fn is_valid_message(message: &str) -> bool {
    !message.trim().is_empty() && !message.chars().any(|c| c.is_control())
}

/// The label somebody gave a stash, out of its reflog subject; empty
/// where git wrote the whole subject itself.
///
/// git leaves three shapes:
/// - `WIP on <branch>: <abbrev> <subject>` — pushed with no message. It
///   names the commit the work stood on, not the work, so it answers empty.
/// - `On <branch>: <label>` — pushed with `--message`. Cut at the first
///   `": "`, since a detached HEAD puts `(no branch)` in that slot.
/// - `<label>` — put there by `stash store` ([`rename`]).
///
/// Nothing marks where a prefix ends, so a label that opens like one is
/// misread: `On second thought: …` loses its first words, and one opening
/// `WIP on ` answers empty (read by the caller as unnamed). Accepted.
#[must_use]
pub fn label_in(message: &str) -> &str {
    if message.starts_with("WIP on ") {
        return "";
    }
    if let Some((_, label)) = message
        .strip_prefix("On ")
        .and_then(|rest| rest.split_once(": "))
    {
        return label;
    }
    message
}

/// `git stash drop`: discards the entry [`place`] found, by the name it
/// gave. The caller confirms first.
pub async fn drop(
    executor: &GitExecutor,
    workdir: &Path,
    placed: &Placed,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["stash", "drop", &placed.name]);
    executor.run(cmd, cancel).await.map(|_| ())
}

#[cfg(test)]
mod tests;
