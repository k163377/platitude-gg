//! One entry found by its commit in the list as it stands, and dropped from it.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use super::StashParseError;
use crate::error::GitError;
use crate::oid::Oid;
use crate::process::{GitCommand, GitExecutor};

/// `--format=` for the listing [`place`] reads, with `-z` and
/// `--date=unix`: the reflog selector — `stash@{<its reflog time>}` under
/// that date format —, the commit and the reflog subject.
const PLACE_FORMAT_ARG: &str = "--format=%gd%x00%H%x00%gs";

const PLACE_FIELDS: usize = 3;

/// A stash entry found in the list as a write runs ([`place`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub oid: Oid,
    /// The reflog subject, as [`super::StashEntry::message`].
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
pub(super) async fn find(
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
mod tests {
    use super::super::testkit::{BASE, SHA, z};
    use super::*;

    /// `stash list -z --date=unix` names each entry by its reflog second.
    #[test]
    fn the_place_listing_reads_each_entry_s_reflog_second() {
        let bytes = z(&[
            "stash@{1796428804}",
            SHA,
            "On main: s4",
            "stash@{1796428803}",
            BASE,
            "On main: s3",
        ]);
        let listed = parse_placed(&bytes).unwrap();
        let times: Vec<i64> = listed.iter().map(|entry| entry.time).collect();
        assert_eq!(times, [1_796_428_804, 1_796_428_803]);
        assert_eq!(listed[1].message, "On main: s3");
        assert!(parse_placed(b"").unwrap().is_empty());
        assert!(parse_placed(&z(&["stash@{0}", SHA])).is_err());
    }

    /// The list newest first, one entry per reflog second given.
    fn list_of(times: &[i64]) -> Vec<Listed> {
        times
            .iter()
            .map(|&time| Listed {
                time,
                oid: crate::oid::Oid::from_hex_str(SHA).unwrap(),
                message: String::new(),
            })
            .collect()
    }

    /// git removes the newest entry older than the date it is given, so an
    /// entry no newer one shares a second with is named by its second plus
    /// one — an older one sharing it changes nothing.
    #[test]
    fn an_entry_no_newer_one_shares_a_second_with_is_named_by_its_time() {
        assert_eq!(
            name_at(&list_of(&[400, 300, 200, 100]), 2),
            "stash@{1970-01-01 00:03:21 +0000}"
        );
        assert_eq!(
            name_at(&list_of(&[400, 300, 200, 200]), 2),
            "stash@{1970-01-01 00:03:21 +0000}"
        );
    }

    /// Where its time would name another entry — a newer one in its second, or
    /// times out of the list's order — it is named by its number.
    #[test]
    fn an_entry_its_time_cannot_single_out_is_named_by_its_number() {
        assert_eq!(name_at(&list_of(&[400, 200, 200, 100]), 2), "stash@{2}");
        assert_eq!(name_at(&list_of(&[400, 300, 200, 250]), 2), "stash@{2}");
        assert_eq!(name_at(&list_of(&[150, 300, 200, 100]), 2), "stash@{2}");
    }

    #[test]
    fn a_second_is_written_as_a_utc_date_git_reads() {
        assert_eq!(utc_date(0), "1970-01-01 00:00:00 +0000");
        assert_eq!(utc_date(-1), "1969-12-31 23:59:59 +0000");
        assert_eq!(utc_date(951_782_400), "2000-02-29 00:00:00 +0000");
        assert_eq!(utc_date(1_796_428_805), "2026-12-05 00:00:05 +0000");
    }
}
