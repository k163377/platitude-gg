//! The configured remotes themselves: reading them, adding one, removing
//! one, correcting a URL, and the config reads a push plan plans from. The
//! push marks are [`super::marks`].

use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::config;
use crate::error::GitError;
use crate::process::{GitCommand, GitExecutor};

use super::marks::{KeptMarks, kept_marks};

/// A configured remote.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Remote {
    pub name: String,
    pub fetch_url: String,
    /// `remote.<name>.pushurl` when set, otherwise the fetch URL.
    pub push_url: String,
    /// `remote.<name>.fetch`, every refspec in the order git reads them:
    /// what decides whose a tracking ref is ([`super::Owners`]).
    pub fetch: Vec<String>,
}

/// The configured remotes and the marks ([`KeptMarks`]), read together
/// because one stat of the one config file drops both
/// (`RepoSession::remotes`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Remotes {
    pub list: Vec<Remote>,
    pub marks: KeptMarks,
}

/// Both reads at once — what the session keeps.
pub async fn read(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Remotes, GitError> {
    Ok(Remotes {
        list: list(executor, workdir, cancel).await?,
        marks: kept_marks(executor, workdir, cancel).await?,
    })
}

/// Lists configured remotes from config keys, not `git remote -v`'s
/// human-facing output, with their fetch refspecs in the same read.
pub async fn list(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Vec<Remote>, GitError> {
    let out = config::get_regexp(
        executor,
        workdir,
        r"^remote\..*\.(url|pushurl|fetch)$",
        cancel,
    )
    .await?;
    Ok(parse_remote_config(&out))
}

fn parse_remote_config(bytes: &[u8]) -> Vec<Remote> {
    let mut remotes: Vec<Remote> = Vec::new();
    // Held apart until the URLs are in: a refspec makes no remote.
    let mut fetch: Vec<(String, String)> = Vec::new();
    for record in config::parse_z_records(bytes) {
        // A remote is its URL; a key written without one names nothing.
        let Some(value) = record.value() else {
            continue;
        };
        // A remote name may contain dots: the field is the last segment.
        let Some(rest) = record.key().strip_prefix("remote.") else {
            continue;
        };
        let Some((name, field)) = rest.rsplit_once('.') else {
            continue;
        };
        if field == "fetch" {
            if !value.is_empty() {
                fetch.push((name.to_string(), value.to_string()));
            }
            continue;
        }
        let entry = match remotes.iter_mut().find(|r| r.name == name) {
            Some(existing) => existing,
            None => {
                remotes.push(Remote {
                    name: name.to_string(),
                    ..Default::default()
                });
                // The push above guarantees a last element.
                match remotes.last_mut() {
                    Some(e) => e,
                    None => continue,
                }
            }
        };
        match field {
            "url" => {
                entry.fetch_url = value.to_string();
                if entry.push_url.is_empty() {
                    entry.push_url = value.to_string();
                }
            }
            "pushurl" => entry.push_url = value.to_string(),
            _ => {}
        }
    }
    for (name, refspec) in fetch {
        if let Some(remote) = remotes.iter_mut().find(|remote| remote.name == name) {
            remote.fetch.push(refspec);
        }
    }
    remotes.sort_by(|a, b| a.name.cmp(&b.name));
    remotes
}

/// `git remote add <name> <url>`.
///
/// Nothing is contacted: a bad URL is found only by the next push, and the
/// remote survives it (hence [`set_url`]). The dialog turns a name down
/// first (`ref_name::refusal` — git's `valid_remote_name` checks it as
/// `refs/remotes/<name>/test`: `a/b`, `HEAD` and `x.` taken, measured on
/// 2.55); git's refusals of the rest arrive as its own text.
pub async fn add(
    executor: &GitExecutor,
    workdir: &Path,
    name: &str,
    url: &str,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["remote", "add", "--end-of-options", name, url]);
    executor.run(cmd, cancel).await?;
    Ok(())
}

/// `git remote set-url <name> <url>` — the way back from a URL typed wrong.
pub async fn set_url(
    executor: &GitExecutor,
    workdir: &Path,
    name: &str,
    url: &str,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd =
        GitCommand::new()
            .cwd(workdir)
            .args(["remote", "set-url", "--end-of-options", name, url]);
    executor.run(cmd, cancel).await?;
    Ok(())
}

/// `git remote remove <name>`, and the origin mark git leaves naming it.
///
/// git takes the remote's section, its remote-tracking refs with their
/// reflogs, every `branch.<b>.remote` / `.merge` / `.pushRemote` naming
/// it, and a `remote.pushDefault` naming it in this repository's own file
/// (measured — `remote_remove_integration`). It leaves
/// `checkout.defaultRemote`, the other half of the origin mark
/// ([`super::OriginMarks`]), which is taken off here so the two go
/// together — in this repository's file only, as every clear of the app's
/// ([`super::clear_origin`]); a mark in the global file stays, naming a
/// remote that is not there. Commits only those refs held leave the
/// history here; what is over there is not touched.
///
/// git refuses a name this repository's own file does not define (exit 2,
/// `No such remote`) — a remote of the global file included — and the
/// mark stays as it was.
pub async fn remove(
    executor: &GitExecutor,
    workdir: &Path,
    name: &str,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["remote", "remove", "--end-of-options", name]);
    executor.run(cmd, cancel).await?;
    super::marks::unmark_checkout_default(executor, workdir, name, cancel).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::z;
    #[test]
    fn parses_urls_and_push_urls() {
        let bytes = z(&[
            "remote.origin.url\nhttps://example.invalid/a.git",
            "remote.origin.pushurl\nssh://example.invalid/a.git",
            "remote.upstream.url\nhttps://example.invalid/b.git",
        ]);
        let remotes = parse_remote_config(&bytes);
        assert_eq!(remotes.len(), 2);
        assert_eq!(remotes[0].name, "origin");
        assert_eq!(remotes[0].fetch_url, "https://example.invalid/a.git");
        assert_eq!(remotes[0].push_url, "ssh://example.invalid/a.git");
        assert_eq!(remotes[1].name, "upstream");
        assert_eq!(
            remotes[1].push_url, remotes[1].fetch_url,
            "push falls back to the fetch URL"
        );
    }

    /// Every refspec, in order, on the remote it is under; one under a
    /// name with no URL makes no remote.
    #[test]
    fn fetch_refspecs_ride_their_remote_in_order() {
        let bytes = z(&[
            "remote.origin.fetch\n+refs/heads/*:refs/remotes/origin/*",
            "remote.origin.url\nhttps://example.invalid/a.git",
            "remote.origin.fetch\n+refs/pull/*/head:refs/remotes/origin/pr/*",
            "remote.stray.fetch\n+refs/heads/*:refs/remotes/stray/*",
        ]);
        let remotes = parse_remote_config(&bytes);
        assert_eq!(remotes.len(), 1);
        assert_eq!(
            remotes[0].fetch,
            [
                "+refs/heads/*:refs/remotes/origin/*",
                "+refs/pull/*/head:refs/remotes/origin/pr/*"
            ]
        );
    }

    #[test]
    fn remote_names_may_contain_dots() {
        let bytes = z(&["remote.my.fork.url\nfile:///tmp/x"]);
        let remotes = parse_remote_config(&bytes);
        assert_eq!(remotes[0].name, "my.fork");
    }

    #[test]
    fn empty_config_yields_no_remotes() {
        assert!(parse_remote_config(b"").is_empty());
    }

    /// A name and a URL are handed over after `--end-of-options`, so a name
    /// the reader typed with a leading `-` is judged by git as a name.
    #[tokio::test]
    async fn adding_correcting_and_removing_a_remote_name_it_and_its_url_as_values() {
        let (exec, asked) = crate::refusing::git();
        let cancel = CancellationToken::new();
        let workdir = crate::refusing::nowhere();
        add(&exec, &workdir, "-o", "file:///far", &cancel)
            .await
            .expect_err("there is no git here to add with");
        set_url(&exec, &workdir, "-o", "file:///near", &cancel)
            .await
            .expect_err("there is no git here to correct with");
        remove(&exec, &workdir, "-o", &cancel)
            .await
            .expect_err("there is no git here to remove with");
        assert_eq!(
            asked.displays(),
            [
                "git remote add --end-of-options -o file:///far",
                "git remote set-url --end-of-options -o file:///near",
                "git remote remove --end-of-options -o",
            ]
        );
    }
}
