//! A remote `git remote remove` took (`remote::remove`): read before it
//! goes ([`remote_before`]), noted once it went ([`record_remote_remove`]),
//! read back off the note ([`read_back`]), and put back ([`restore`]).
//!
//! What goes (measured — `remote_remove_integration`): the remote's section
//! in this repository's own file, its remote-tracking refs with their
//! reflogs, the `branch.<b>.remote` / `.merge` / `.pushRemote` naming it,
//! the local `remote.pushDefault` naming it, and the local
//! `checkout.defaultRemote` naming it, which the app takes beside
//! (`remote::marks`).
//!
//! **What is noted is this repository's own: the settings and what named
//! the remote — never its remote-tracking refs** (user decision — ask
//! before changing). Those are the remote as the last fetch saw it, which
//! says nothing of it now: put back, they would stand branches and commits
//! the remote may no longer have as its own. The note holds no commit, and
//! the log draws nothing for it on the graph; a fetch reads the remote
//! again.
//!
//! The note's trailers: `Removed-remote:` the name — not `Remote:`, which
//! on every other line names the remote a discard reached; `Setting:` each
//! key of the section, `<variable> <value>`, in the file's order;
//! `Upstream-of:` each branch measured against it, `<branch> <merge>`;
//! `Push-remote-of:` each branch pushing to it; `Mark:` each origin mark
//! that named it, by its key.

use std::collections::HashSet;
use std::path::Path;

use tokio_util::sync::CancellationToken;

use super::records::Line;
use crate::config::{self, ConfigScope};
use crate::error::GitError;
use crate::process::{GitCommand, GitExecutor};

/// The origin marks the remove takes where they name the remote, as a
/// restore writes them back (`remote::OriginMarks`).
const MARKS: [&str; 2] = ["remote.pushDefault", "checkout.defaultRemote"];

/// What a remove took of this repository's own, and what a restore puts
/// back.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RemovedRemote {
    pub name: String,
    /// Its keys in this repository's own file, in their order: the
    /// variable as git prints it (lower-cased — `pushurl`) and its value; a
    /// key written with none as `true`, which is what git reads it as.
    pub settings: Vec<(String, String)>,
    /// The branches measured against it, each with a `branch.<b>.merge`
    /// value — empty where it had none.
    pub upstreams: Vec<(String, String)>,
    /// The branches that pushed to it (`branch.<b>.pushRemote`).
    pub push_remote_of: Vec<String>,
    /// The origin marks of this repository's own file that named it, by
    /// key ([`MARKS`]).
    pub marks: Vec<String>,
}

impl RemovedRemote {
    /// Where it fetched from: its first `url`, empty for none.
    pub fn url(&self) -> &str {
        self.settings
            .iter()
            .find(|(variable, _)| variable == "url")
            .map_or("", |(_, value)| value.as_str())
    }

    fn trailers(&self) -> Vec<(&'static str, String)> {
        let mut trailers = vec![
            ("Operation", "remove remote".to_string()),
            ("Removed-remote", self.name.clone()),
        ];
        let pairs = |key: &'static str, pairs: &[(String, String)]| {
            pairs
                .iter()
                .map(move |(a, b)| (key, format!("{a} {b}")))
                .collect::<Vec<_>>()
        };
        trailers.extend(pairs("Setting", &self.settings));
        trailers.extend(pairs("Upstream-of", &self.upstreams));
        trailers.extend(
            self.push_remote_of
                .iter()
                .map(|branch| ("Push-remote-of", branch.clone())),
        );
        trailers.extend(self.marks.iter().map(|key| ("Mark", key.clone())));
        trailers
    }
}

/// Reads the remote `name` before a remove: one read of the keys it and
/// the remove touch in this repository's own file.
pub async fn remote_before(
    executor: &GitExecutor,
    workdir: &Path,
    name: &str,
    cancel: &CancellationToken,
) -> Result<RemovedRemote, GitError> {
    let literal = config::regexp_literal(name);
    let pattern = format!(
        r"^(remote\.{literal}\.[^.]*|branch\..*\.(remote|merge|pushremote)|remote\.pushdefault|checkout\.defaultremote)$"
    );
    let found = config::get_regexp_at(
        executor,
        workdir,
        ConfigScope::Local,
        &pattern,
        "the remote's settings",
        cancel,
    )
    .await?;
    Ok(configured(name, &found))
}

/// The remote's keys and what names it, off one `-z` read of this
/// repository's own file — for a key set more than once there, its last
/// value is the one git goes by.
fn configured(name: &str, found: &[u8]) -> RemovedRemote {
    let own = format!("remote.{name}.");
    let mut remote = RemovedRemote {
        name: name.to_string(),
        ..RemovedRemote::default()
    };
    // (branch, the last value) for `.remote` and `.pushremote`; every `.merge`.
    let mut measured: Vec<(String, String)> = Vec::new();
    let mut pushed: Vec<(String, String)> = Vec::new();
    let mut merges: Vec<(String, String)> = Vec::new();
    let mut marks: Vec<(&str, String)> = Vec::new();
    let last = |list: &mut Vec<(String, String)>, branch: &str, value: &str| {
        list.retain(|(b, _)| b != branch);
        list.push((branch.to_string(), value.to_string()));
    };
    for record in config::parse_z_records(found) {
        let key = record.key();
        let value = record.value().unwrap_or("true");
        if let Some(variable) = key.strip_prefix(&own) {
            remote
                .settings
                .push((variable.to_string(), value.to_string()));
        } else if let Some(mark) = MARKS
            .into_iter()
            .find(|mark| mark.eq_ignore_ascii_case(key))
        {
            marks.retain(|(m, _)| *m != mark);
            marks.push((mark, value.to_string()));
        } else if let Some(rest) = key.strip_prefix("branch.") {
            if let Some(branch) = rest.strip_suffix(".remote") {
                last(&mut measured, branch, value);
            } else if let Some(branch) = rest.strip_suffix(".pushremote") {
                last(&mut pushed, branch, value);
            } else if let Some(branch) = rest.strip_suffix(".merge") {
                merges.push((branch.to_string(), value.to_string()));
            }
        }
    }
    for (branch, _) in measured.iter().filter(|(_, value)| value == name) {
        let mut theirs = merges.iter().filter(|(b, _)| b == branch).peekable();
        if theirs.peek().is_none() {
            remote.upstreams.push((branch.clone(), String::new()));
        }
        remote.upstreams.extend(theirs.cloned());
    }
    remote.push_remote_of = pushed
        .into_iter()
        .filter(|(_, value)| value == name)
        .map(|(branch, _)| branch)
        .collect();
    remote.marks = marks
        .into_iter()
        .filter(|(_, value)| value == name)
        .map(|(mark, _)| mark.to_string())
        .collect();
    remote
}

/// Notes a remote removed, as [`remote_before`] read it: a note on nothing
/// (the empty tree, no parent).
pub async fn record_remote_remove(
    executor: &GitExecutor,
    workdir: &Path,
    git_dir: &Path,
    remote: &RemovedRemote,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let summary = format!("remove remote {}", remote.name);
    super::record::note(
        executor,
        workdir,
        git_dir,
        None,
        &summary,
        &remote.trailers(),
        cancel,
    )
    .await
}

/// The remote a `remove remote` line names; `None` for one with no name.
pub(super) fn read_back(line: &Line) -> Option<RemovedRemote> {
    let name = line.get("Removed-remote");
    if name.is_empty() {
        return None;
    }
    let pairs = |key: &str| -> Vec<(String, String)> {
        line.all(key)
            .into_iter()
            .map(|value| {
                let (a, b) = value.split_once(' ').unwrap_or((value, ""));
                (a.to_string(), b.to_string())
            })
            .collect()
    };
    let singles =
        |key: &str| -> Vec<String> { line.all(key).into_iter().map(str::to_string).collect() };
    Some(RemovedRemote {
        name: name.to_string(),
        settings: pairs("Setting"),
        upstreams: pairs("Upstream-of"),
        push_remote_of: singles("Push-remote-of"),
        marks: singles("Mark"),
    })
}

/// Puts `remote` back — only adding: refused where this repository's own
/// file has any key of a remote of its name now, as `git remote add` is
/// (v2.43.0 `remote.c`: any `remote.<name>.*` of the repository's files
/// makes it `configured_in_repo`; one of the global file does not); then
/// its settings in their order, then what named it where nothing has taken
/// the place since ([`links`]). No remote-tracking ref: the remote's own
/// are read again by a fetch.
///
/// One `git config` a key: a write git turns down part-way (another
/// program holding the file's lock) leaves the keys before it, and the
/// entry listed — whose restore that half is then refused by, as `git
/// remote add` refuses it, until the remote is removed again.
pub(super) async fn restore(
    executor: &GitExecutor,
    workdir: &Path,
    remote: &RemovedRemote,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let literal = config::regexp_literal(&remote.name);
    let standing = config::get_regexp_at(
        executor,
        workdir,
        ConfigScope::Local,
        &format!(r"^remote\.{literal}\.[^.]*$"),
        "the remote's settings",
        cancel,
    )
    .await?;
    if !standing.is_empty() {
        return Err(GitError::Rejected {
            message: format!(
                "This repository already has a remote called {}",
                remote.name
            ),
        });
    }
    for (variable, value) in &remote.settings {
        let key = format!("remote.{}.{variable}", remote.name);
        write_key(executor, workdir, &key, value, true, cancel).await?;
    }
    if remote.upstreams.is_empty() && remote.push_remote_of.is_empty() && remote.marks.is_empty() {
        return Ok(());
    }
    let pattern =
        r"^(branch\..*\.(remote|merge|pushremote)|remote\.pushdefault|checkout\.defaultremote)$";
    let branches = GitCommand::new().cwd(workdir).args([
        "for-each-ref",
        "--format=%(refname:lstrip=2)",
        "refs/heads/",
    ]);
    let (now, branches) = tokio::try_join!(
        config::get_regexp_at(
            executor,
            workdir,
            ConfigScope::Local,
            pattern,
            "what names the remotes",
            cancel
        ),
        executor.run(branches, cancel),
    )?;
    let branches = branches.stdout_utf8();
    let standing: HashSet<&str> = branches.lines().collect();
    for (key, value, add) in links(remote, &now, &standing) {
        write_key(executor, workdir, &key, &value, add, cancel).await?;
    }
    Ok(())
}

/// The keys that put back what named `remote`, against this repository's
/// own file as it reads `now` and the branches `standing`: an upstream where
/// the branch stands and has neither `.remote` nor `.merge` now — a
/// `.merge` left there would pair with the remote's name into an upstream
/// nobody set; a push remote where the branch stands and has none now; a
/// mark where the file sets none now. `(key, value, added)`, `added` for a
/// key that takes more than one value.
fn links(
    remote: &RemovedRemote,
    now: &[u8],
    standing: &HashSet<&str>,
) -> Vec<(String, String, bool)> {
    // Keys as git prints them: section and variable lower-cased, a branch's
    // name as it is.
    let set: HashSet<String> = config::parse_z_records(now)
        .map(|record| record.key().to_string())
        .collect();
    let unset =
        |branch: &str, variable: &str| !set.contains(&format!("branch.{branch}.{variable}"));
    let mut keys = Vec::new();
    let mut measured: Vec<&str> = Vec::new();
    for (branch, merge) in &remote.upstreams {
        let branch = branch.as_str();
        if !standing.contains(branch) || !unset(branch, "remote") || !unset(branch, "merge") {
            continue;
        }
        if !measured.contains(&branch) {
            measured.push(branch);
            keys.push((
                format!("branch.{branch}.remote"),
                remote.name.clone(),
                false,
            ));
        }
        if !merge.is_empty() {
            keys.push((format!("branch.{branch}.merge"), merge.clone(), true));
        }
    }
    for branch in &remote.push_remote_of {
        if standing.contains(branch.as_str()) && unset(branch, "pushremote") {
            keys.push((
                format!("branch.{branch}.pushRemote"),
                remote.name.clone(),
                false,
            ));
        }
    }
    for mark in &remote.marks {
        if !set.contains(&mark.to_ascii_lowercase()) {
            keys.push((mark.clone(), remote.name.clone(), false));
        }
    }
    keys
}

/// `git config --local [--add] <key> <value>`. A value starting with `-`
/// stays a value: git stops reading options at the key.
async fn write_key(
    executor: &GitExecutor,
    workdir: &Path,
    key: &str,
    value: &str,
    add: bool,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let mut cmd = GitCommand::new().cwd(workdir).args(["config", "--local"]);
    if add {
        cmd = cmd.arg("--add");
    }
    executor.run(cmd.args([key, value]), cancel).await.map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::z;

    #[test]
    fn the_remotes_keys_and_what_names_it_are_read_and_no_other_remotes() {
        let found = z(&[
            "remote.fork.url\nfile:///fork",
            "remote.fork.fetch\n+refs/heads/*:refs/remotes/fork/*",
            "remote.fork.fetch\n+refs/tags/*:refs/tags/*",
            "remote.fork.prune",
            "branch.main.remote\norigin",
            "branch.main.merge\nrefs/heads/main",
            "branch.main.pushremote\nfork",
            "branch.feat.remote\nfork",
            "branch.feat.merge\nrefs/heads/feat",
            "branch.bare.remote\nfork",
            "remote.pushdefault\nfork",
            "checkout.defaultremote\norigin",
        ]);
        let remote = configured("fork", &found);
        assert_eq!(
            remote.settings,
            [
                ("url".to_string(), "file:///fork".to_string()),
                (
                    "fetch".to_string(),
                    "+refs/heads/*:refs/remotes/fork/*".to_string()
                ),
                ("fetch".to_string(), "+refs/tags/*:refs/tags/*".to_string()),
                ("prune".to_string(), "true".to_string()),
            ]
        );
        assert_eq!(
            remote.upstreams,
            [
                ("feat".to_string(), "refs/heads/feat".to_string()),
                ("bare".to_string(), String::new()),
            ]
        );
        assert_eq!(remote.push_remote_of, ["main"]);
        assert_eq!(remote.marks, ["remote.pushDefault"]);
    }

    /// For a key set twice in the file, the last value is the one git goes
    /// by — and so the one the remove looked at.
    #[test]
    fn the_last_value_of_a_key_decides_what_names_the_remote() {
        let found = z(&[
            "branch.main.remote\nfork",
            "branch.main.remote\norigin",
            "remote.pushdefault\norigin",
            "remote.pushdefault\nfork",
        ]);
        let remote = configured("fork", &found);
        assert!(remote.upstreams.is_empty());
        assert_eq!(remote.marks, ["remote.pushDefault"]);
    }

    #[test]
    fn what_has_taken_the_place_since_stays_and_a_branch_gone_takes_nothing() {
        let remote = RemovedRemote {
            name: "fork".into(),
            upstreams: vec![
                ("feat".into(), "refs/heads/feat".into()),
                ("moved".into(), "refs/heads/moved".into()),
                ("gone".into(), "refs/heads/gone".into()),
                ("Half".into(), "refs/heads/half".into()),
                ("multi".into(), "refs/heads/one".into()),
                ("multi".into(), "refs/heads/two".into()),
            ],
            push_remote_of: vec!["feat".into(), "moved".into()],
            marks: vec!["remote.pushDefault".into(), "checkout.defaultRemote".into()],
            ..RemovedRemote::default()
        };
        let now = z(&[
            "branch.moved.remote\norigin",
            "branch.moved.merge\nrefs/heads/moved",
            "branch.moved.pushremote\norigin",
            "branch.Half.merge\nrefs/heads/kept",
            "checkout.defaultremote\norigin",
        ]);
        // `Half` keeps a `.merge` of its own and no `.remote`: no upstream
        // for git, and none the restore makes of it.
        let standing: HashSet<&str> = ["feat", "moved", "Half", "multi"].into_iter().collect();
        assert_eq!(
            links(&remote, &now, &standing),
            [
                ("branch.feat.remote".to_string(), "fork".to_string(), false),
                (
                    "branch.feat.merge".to_string(),
                    "refs/heads/feat".to_string(),
                    true
                ),
                ("branch.multi.remote".to_string(), "fork".to_string(), false),
                (
                    "branch.multi.merge".to_string(),
                    "refs/heads/one".to_string(),
                    true
                ),
                (
                    "branch.multi.merge".to_string(),
                    "refs/heads/two".to_string(),
                    true
                ),
                (
                    "branch.feat.pushRemote".to_string(),
                    "fork".to_string(),
                    false
                ),
                ("remote.pushDefault".to_string(), "fork".to_string(), false),
            ]
        );
    }
}
