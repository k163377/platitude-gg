//! Which corpus a directory holds: the counts this generator describes,
//! and the token a measurement is compared under.

use std::path::Path;
use std::process::{Command, Stdio};

use super::{git, shape, tree};

/// Whether what is on disk is what this generator describes: a corpus
/// built before the constants moved still has a `.git`, refs and a token,
/// and only the counts say it is stale. They catch a half-finished or
/// superseded build; moved lane widths or file sizes leave them standing,
/// and the record's token says that.
pub(super) fn holds_its_shape(commits: &str, refs: usize, at: &Path) -> Result<(), String> {
    let wanted_refs = shape::REFS as usize;
    let wanted_commits = shape::COMMITS.to_string();
    let tracked = git(at, &["ls-files"])?.lines().count();
    let wanted_tracked = tree::TRACKED as usize;
    let off = |what: &str, is: String, wants: String| {
        format!(
            "the corpus at {} has {is} {what} where this generator describes {wants} — it was \
             built by another version of it, or a build of it did not finish. Rebuild with: \
             cargo xtask corpus --force",
            at.display()
        )
    };
    if commits != wanted_commits {
        return Err(off("commits", commits.to_string(), wanted_commits));
    }
    if refs != wanted_refs {
        return Err(off("refs", refs.to_string(), wanted_refs.to_string()));
    }
    // A half-written checkout gets this wrong while the counts above
    // still answer.
    if tracked.abs_diff(wanted_tracked) > tree::SPARE as usize {
        return Err(off(
            "tracked files",
            tracked.to_string(),
            wanted_tracked.to_string(),
        ));
    }
    Ok(())
}

/// The same fingerprint `perf` takes, so the two agree on what this is.
pub(super) fn token(at: &Path, refs: &str) -> Result<String, String> {
    let mut child = Command::new("git")
        .current_dir(at)
        .args(["hash-object", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not fingerprint the corpus: {e}"))?;
    write_all(&mut child, refs)?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn write_all(child: &mut std::process::Child, input: &str) -> Result<(), String> {
    use std::io::Write;
    child
        .stdin
        .take()
        .ok_or("git took no standard input")?
        .write_all(input.as_bytes())
        .map_err(|e| format!("writing to git: {e}"))
}
