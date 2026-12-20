//! `cargo xtask corpus` itself: build what is missing, stand its
//! worktrees, and say what the repository holds.

use std::path::{Path, PathBuf};

use super::build::build;
use super::identity::{holds_its_shape, token};
use super::place::{clearable, default_path, given_path};
use super::readings::readings;
use super::{git, probe, worktrees};

pub fn run(args: &[String]) -> Result<(), String> {
    let mut force = false;
    let mut path = None;
    let mut reference = None;
    let mut wanted = None;
    let mut probe = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--force" => force = true,
            "--probe" => probe = true,
            "--path" => {
                i += 1;
                path = Some(PathBuf::from(
                    args.get(i).ok_or("--path needs a directory")?,
                ));
            }
            "--against" => {
                i += 1;
                reference = Some(PathBuf::from(
                    args.get(i).ok_or("--against needs a repository")?,
                ));
            }
            "--worktrees" => {
                i += 1;
                wanted = Some(args.get(i).and_then(|n| n.parse::<usize>().ok()).ok_or(
                    "--worktrees takes how many worktrees stand beside the corpus, 0 for none",
                )?);
            }
            other => return Err(format!("corpus does not take {other:?}")),
        }
        i += 1;
    }
    if let Some(other) = reference {
        if force || path.is_some() || wanted.is_some() {
            return Err("--against only reads: drop --force, --path or --worktrees".to_string());
        }
        return against(&other);
    }
    let at = path.map_or_else(default_path, given_path)?;
    if force && at.exists() {
        clearable(&at)?;
        std::fs::remove_dir_all(&at)
            .map_err(|e| format!("could not clear {}: {e}", at.display()))?;
    }
    if !at.join(".git").is_dir() {
        // Announced like a build (`still`) only here: a corpus already
        // there is only read.
        let _busy = crate::still::busy(&crate::tree::workspace_root(), "corpus")?;
        build(&at)?;
    }
    if let Some(count) = wanted {
        worktrees::set_worktrees(&at, count)?;
    }
    if probe {
        return probe::run(&at, &worktrees::nth_worktree_path(&at, 1));
    }
    report(&at)
}

/// Where the corpus is, what it holds, and how to measure against it.
fn report(at: &Path) -> Result<(), String> {
    let refs = git(at, &["show-ref"])?;
    let commits = git(at, &["rev-list", "--all", "--count"])?;
    // The worktrees' branches (`worktrees::stand_worktrees`) are not counted, but
    // stay in the token a run is compared under.
    let counted = refs
        .lines()
        .filter(|l| !l.is_empty() && !l.contains(" refs/heads/pgg-worktree-"))
        .count();
    holds_its_shape(commits.trim(), counted, at)?;
    println!("corpus: {}", at.display());
    println!(
        "  commits {} | refs {} | token {}",
        commits.trim(),
        counted,
        token(at, &refs)?
    );
    readings(at)?;
    println!(
        "  measure it with: PGGDEV_ALLOW_GUI=1 cargo xtask perf --repo {} --runs 5",
        at.display()
    );
    Ok(())
}

/// The same readings of a repository this generator did not build, so
/// both columns of a distance table come from one implementation of each
/// definition (window, lane, chip).
///
/// Read only: the reference is somebody's working clone, so nothing here
/// writes to it, down to the status (`readings::worktree`).
fn against(at: &Path) -> Result<(), String> {
    let refs = git(at, &["show-ref"])?;
    let commits = git(at, &["rev-list", "--all", "--count"])?;
    let counted = refs.lines().filter(|line| !line.is_empty()).count();
    println!("reference: {}", at.display());
    println!("  commits {} | refs {counted}", commits.trim());
    readings(at)
}
