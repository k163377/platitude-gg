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
            Self::Ready => "ready",
        }
    }

    /// The standing [`Self::as_str`] words; `None` for any other word — the
    /// empty one a tree not read yet carries.
    pub fn from_word(word: &str) -> Option<Self> {
        [Self::Unborn, Self::Conflicts, Self::Clean, Self::Ready]
            .into_iter()
            .find(|standing| standing.as_str() == word)
    }
}

/// The standing, off a status already in hand (no git runs).
/// `head_missing`: no commit yet (`WorktreeStatus::branch_oid` is `None`).
/// The one place a stash's availability is decided: the band's
/// `BandStashButton.mode` reads it, and the menu type greys a file row's
/// `stash` off it (`menu::stash_why`, which the button's tip says too).
pub fn standing(head_missing: bool, counts: &crate::status::Counts) -> StashStanding {
    if head_missing {
        return StashStanding::Unborn;
    }
    if counts.conflicted > 0 {
        return StashStanding::Conflicts;
    }
    if counts.staged + counts.unstaged + counts.untracked == 0 {
        return StashStanding::Clean;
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

/// The forms of `stash push`. The app's presses all run `-u` and pass no
/// options from QML (`RepoTab::stash_push`); `keep_index` (`--keep-index`)
/// and `staged_only` (`--staged`) live here only, netted by
/// `stash_integration`. `--staged` with a file changed in both the index
/// and the tree makes the entry and then fails to take it out of the
/// tree, so a UI offering it needs a way to turn that case down first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PushOptions {
    pub include_untracked: bool,
    pub keep_index: bool,
    pub staged_only: bool,
}

/// Commit `refs/stash` points at, or `None` with no stash at all.
///
/// Compared before and after a [`push`]: on a clean tree `git stash push`
/// exits 0 having created nothing, and `stash@{0}` is the older entry.
pub async fn tip(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Option<String>, GitError> {
    // Exit 1 is the answer "no stash here".
    let cmd = GitCommand::new().cwd(workdir).answers_by_code(1).args([
        "rev-parse",
        "--verify",
        "--quiet",
        "refs/stash",
    ]);
    let out = executor.run_unchecked(cmd, cancel).await?;
    if out.code != 0 {
        return Ok(None);
    }
    let text = out.stdout_utf8().trim().to_string();
    Ok((!text.is_empty()).then_some(text))
}

pub async fn push(
    executor: &GitExecutor,
    workdir: &Path,
    message: &str,
    options: PushOptions,
    paths: &[String],
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let mut cmd = GitCommand::new().cwd(workdir).args(["stash", "push"]);
    if options.include_untracked {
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
    executor.run(cmd, cancel).await.map(|_| ())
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

/// The drop that ends a [`pop`]: nothing to do where the entry has left
/// the list since.
async fn drop_if_listed(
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
/// Answers by code: exit 1 covers both a conflicted restore and, up to
/// 2.55, a no-op (from 2.56 git turns down with 128 and keeps 1 for a
/// conflict), so the caller weighs any non-zero end against the working
/// tree, and the write it belongs to says whether it failed.
///
/// No caller reads the value, only zero or not, so where a write lands does
/// not move with the version (git `786fc39046`): `session::writes::StashWrite::Pop`
/// and apply, `stash_round::pop_back_split_first` and `carried_apply` weigh
/// a non-zero end against the unmerged paths, `build`'s `stash::pop(…)?`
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
