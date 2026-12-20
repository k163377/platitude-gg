//! The stash list as the app shows it.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::oid::Oid;
use crate::process::{GitCommand, GitExecutor};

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
    /// moves it; a write names the entry by `oid` ([`super::place`]).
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

#[cfg(test)]
mod tests {
    use super::super::testkit::{BASE, SHA, z};
    use super::*;

    const HEAD: &str = "cccccccccccccccccccccccccccccccccccccccc";

    #[test]
    fn parses_entries() {
        let parents = format!("{BASE} {SHA}");
        let bytes = z(&[
            "stash@{0}",
            SHA,
            "1700000000",
            "WIP on main: 1234567 subject",
            &parents,
            "",
            "stash@{1}",
            SHA,
            "1699999999",
            "On feature: custom message",
            &parents,
            HEAD,
        ]);
        let stashes = parse_stashes(&bytes).unwrap();
        assert_eq!(stashes.len(), 2);
        assert_eq!(stashes[0].name, "stash@{0}");
        assert_eq!(stashes[0].time, 1_700_000_000);
        assert_eq!(stashes[0].stands, None, "a stash git made");
        assert_eq!(stashes[1].message, "On feature: custom message");
        let oid = |hex: &str| crate::oid::Oid::from_hex_str(hex).unwrap();
        assert_eq!(
            stashes[1].stands,
            Some(crate::discards::Stands {
                made: oid(BASE),
                on: oid(HEAD),
            }),
            "a discard's copy on a base made for it"
        );
    }

    #[test]
    fn empty_output_means_no_stashes() {
        assert!(parse_stashes(b"").unwrap().is_empty());
        assert!(parse_stashes(b"\n").unwrap().is_empty());
    }

    #[test]
    fn wrong_arity_is_an_error() {
        let bytes = z(&["stash@{0}", SHA]);
        assert!(parse_stashes(&bytes).is_err());
    }

    /// Real git's `stash list -z` bytes under tests/fixtures/, regenerated
    /// only by `worktree_state::capture_fixtures` (`tests/fixtures/README.md`).
    #[test]
    fn committed_stash_fixture_parses() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/stash_list.bin");
        let bytes = std::fs::read(&path).unwrap_or_else(|e| {
            panic!(
                "missing fixture {} ({e}); the README.md beside it says how to regenerate it",
                path.display()
            )
        });
        let stashes = parse_stashes(&bytes).unwrap();
        assert_eq!(stashes.len(), 2);
        assert_eq!(stashes[0].name, "stash@{0}");
        assert!(stashes[1].message.contains("first stash メッセージ"));
    }
}
