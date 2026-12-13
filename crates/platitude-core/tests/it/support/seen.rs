//! What a press carries of what its row showed (`session::HeadSeen`, the
//! commit a name's delete holds to), read off the repository for a test
//! that submits a write as the screen would.

use std::path::Path;
use std::process::Command;

use platitude_core::Oid;
use platitude_core::session::{HeadSeen, RepoSession};

/// git's answer to a read in `dir`, trimmed; `None` where it exits non-zero.
fn read(dir: &Path, args: &[&str]) -> Option<String> {
    let nowhere = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", nowhere)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .envs([super::temp::ceiling(), super::exec::no_gpg_home()])
        .env("LC_ALL", "C")
        .output()
        .expect("spawn git");
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn workdir(session: &RepoSession) -> std::path::PathBuf {
    session.workdir().expect("an open session")
}

/// Where HEAD stands in `session`'s worktree now.
pub fn head(session: &RepoSession) -> HeadSeen {
    let dir = workdir(session);
    let branch = read(&dir, &["symbolic-ref", "-q", "HEAD"])
        .map(|full| full.trim_start_matches("refs/heads/").to_string())
        .unwrap_or_default();
    let tip = read(&dir, &["rev-parse", "--verify", "-q", "HEAD"])
        .and_then(|tip| Oid::from_hex(tip.as_bytes()).ok());
    HeadSeen::on(&branch, tip)
}

/// The commit the ref `full` stands on in `session`'s repository now, as
/// its row shows it.
pub fn at(session: &RepoSession, full: &str) -> Oid {
    let commit = read(
        &workdir(session),
        &["rev-parse", "--verify", "-q", &format!("{full}^{{commit}}")],
    )
    .unwrap_or_else(|| panic!("{full} is not here"));
    Oid::from_hex(commit.as_bytes()).expect("an object name")
}
