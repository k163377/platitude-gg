//! Git LFS, as far as this app has to know it: which pending files the
//! `lfs` filter would clean on their way into the index, and whether git
//! can run that filter here. Nothing is converted or fetched — the filter
//! is git's and Git LFS's (the band's `NO LFS` badge: the app's
//! `BandStateGroup.qml`).
//!
//! Without Git LFS the filter is either undefined (git stores the whole
//! file where a pointer belonged) or defined and failing — which `git add`
//! takes whole too, unless the filter is required (it stops). Either way
//! the files are the ones `.gitattributes` gives `filter=lfs`, so that is
//! what is counted; only the required filter's are the ones a discard
//! cannot copy ([`required`]).

use std::collections::HashSet;
use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::process::{GitCommand, GitExecutor};
use crate::status::StatusItem;

/// How many bytes of paths one `check-attr` is handed ([`batches`]). Under
/// Windows' 32767-character command line with room for git's own words: a byte is
/// at most one UTF-16 unit, so a path is never longer there than here.
/// Counted in bytes, not paths: a count of long paths crosses the limit
/// and the spawn itself fails. Batches stay large because the process is
/// most of the price.
const ATTR_BYTES: usize = 24_000;

/// Whether the working tree holds content of this entry still to be
/// staged — what passes the clean filter. A staged side is in the index
/// already (whole, where it was staged without LFS), a rename or copy
/// with nothing unstaged carries the blob it had, and a removal stores
/// nothing; none of them runs the filter again.
pub fn stages_content(item: &StatusItem) -> bool {
    match item {
        StatusItem::Tracked { unstaged, .. } => !matches!(unstaged, 'D' | '.'),
        StatusItem::Unmerged { ours, theirs, .. } => !(*ours == 'D' && *theirs == 'D'),
        StatusItem::Untracked { .. } => true,
    }
}

/// A press on pending files, by the git command it runs — what decides
/// which entries it puts through the `lfs` filter ([`runs_on`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// `git add` (a row's `+`, `Stage file`, `Mark resolved`, a bucket's
    /// `Stage all` / `Mark all resolved`): cleans what it stages
    /// ([`stages_content`]).
    Stage,
    /// `git restore --staged` (a staged row's `−`) and `git reset` (`Unstage
    /// all`): puts HEAD's blob back in the index over a file still standing,
    /// which git has to clean to read the tree again — `reset` in its own
    /// run, `restore` in the next status, which then fails.
    Unstage,
    /// `git restore --worktree` (an unstaged row's discard): smudges the
    /// index's content back onto the file, whatever the change.
    DiscardUnstaged,
    /// `git restore --staged --worktree` (a staged row's discard): smudges
    /// HEAD's content back where HEAD has the path — a rename's by its old
    /// name; an addition only goes.
    DiscardStaged,
    /// `git reset --hard` onto another commit — the screen offers no other
    /// — after the copy of what it throws away
    /// (`session::discard_record::copy_for_reset`), which cleans every
    /// tracked entry's working-tree content: one the copy cannot take turns
    /// the press down whatever the commit, or it would go unrecorded. What
    /// the commit smudges back is the commit's, which no status says: the
    /// press asks git which files it would write through the filter
    /// ([`smudged_by_reset`]) and is turned down on one, before git runs
    /// (`RepoSession::hold_reset`). An untracked file's copy fails too and
    /// the press goes on (`WorktreeModel::hard_reset_not_copied`).
    HardReset,
    /// `git stash push`: cleans what it sets aside — untracked files
    /// included, which the press adds first (`stash::push`) — and then
    /// puts HEAD's content back over what it took ([`head_put_back`]; a
    /// rename's old name only where the push takes it: the whole tree
    /// does, a pathspec of the new name alone does not). The cleaning fails
    /// before anything is set aside; the putting back after the entry is
    /// made, the file left deleted.
    Stash,
}

/// The files of `item` that `press` puts through the `lfs` filter — so,
/// where one needs Git LFS, its filter is required and git cannot run it,
/// the ones git fails on (`clean filter 'lfs' failed` / `smudge filter lfs
/// failed`, exit 128; measured on 2.55 in `tests/it/lfs_integration.rs`'s
/// `periodic`). The entry's own path, and where HEAD's content goes back,
/// HEAD's path for it: a staged rename's old name. Only what the press
/// reaches is asked: a staged row's press on its staged side, an unstaged
/// row's on its unstaged side — and of a hard reset, what fails it
/// whatever commit it goes to ([`Press::HardReset`]).
pub fn runs_on(press: Press, item: &StatusItem) -> impl Iterator<Item = &str> {
    let (own, head) = match (press, item) {
        (Press::Stage, _) => (stages_content(item), false),
        (
            Press::Unstage,
            StatusItem::Tracked {
                staged, unstaged, ..
            },
        ) => (matches!(staged, 'M' | 'T') && *unstaged != 'D', false),
        (Press::DiscardUnstaged, StatusItem::Tracked { unstaged, .. }) => (*unstaged != '.', false),
        (Press::DiscardStaged, StatusItem::Tracked { staged, .. }) => {
            (false, matches!(staged, 'M' | 'T' | 'D' | 'R'))
        }
        (Press::HardReset, StatusItem::Untracked { .. }) => (false, false),
        (Press::HardReset, _) => (stages_content(item), false),
        (Press::Stash, _) => (stages_content(item), head_put_back(item)),
        (Press::Unstage | Press::DiscardUnstaged | Press::DiscardStaged, _) => (false, false),
    };
    let head_path = match item {
        StatusItem::Tracked {
            staged: 'R',
            orig_path: Some(old),
            ..
        } => old.as_str(),
        _ => item.path(),
    };
    [own.then_some(item.path()), head.then_some(head_path)]
        .into_iter()
        .flatten()
}

/// Whether HEAD's content goes back onto the entry's file as the tree is
/// taken back to HEAD (a stash does): HEAD has the path and the index or
/// the tree differs from it. An addition only goes; of a conflict, HEAD's
/// side is git's stage 2, which an `AU` / `UD` / `AA` / `UU` entry holds.
fn head_put_back(item: &StatusItem) -> bool {
    match item {
        StatusItem::Tracked {
            staged, unstaged, ..
        } => match staged {
            'A' | 'C' => false,
            '.' => *unstaged != '.',
            _ => true,
        },
        StatusItem::Unmerged { ours, theirs, .. } => {
            matches!((ours, theirs), ('A', 'U' | 'A') | ('U', 'D' | 'U'))
        }
        StatusItem::Untracked { .. } => false,
    }
}

/// Which of `paths` git's attributes give `filter=lfs` — each once, in the
/// order given.
///
/// Every attribute source counts (`.gitattributes` at any depth,
/// `info/attributes`, `core.attributesFile`), which is why git is asked
/// rather than the files read.
pub async fn filtered(
    executor: &GitExecutor,
    workdir: &Path,
    paths: &[String],
    cancel: &CancellationToken,
) -> Result<Vec<String>, GitError> {
    filtered_by(executor, workdir, None, paths, cancel).await
}

/// [`filtered`], the attributes read where `source` — a commit — has them
/// in place of the working tree's (`check-attr --source`, 2.40).
async fn filtered_by(
    executor: &GitExecutor,
    workdir: &Path,
    source: Option<&str>,
    paths: &[String],
    cancel: &CancellationToken,
) -> Result<Vec<String>, GitError> {
    let mut found = Vec::new();
    // A path named twice is found once, whichever batch names it again.
    let mut seen: HashSet<Vec<u8>> = HashSet::new();
    for batch in batches(paths) {
        let mut cmd = GitCommand::new().cwd(workdir).arg("check-attr");
        if let Some(source) = source {
            cmd = cmd.arg(format!("--source={source}"));
        }
        cmd = cmd.args(["-z", "filter", "--"]);
        for p in batch {
            cmd = cmd.arg(p.as_str());
        }
        let out = executor.run(cmd, cancel).await?;
        // `-z` prints a `path\0filter\0value\0` triple per path, the path
        // as it was handed in.
        let fields: Vec<&[u8]> = out.stdout.split(|b| *b == 0).collect();
        for triple in fields.chunks(3) {
            if let [path, _, b"lfs"] = triple
                && seen.insert(path.to_vec())
            {
                found.push(String::from_utf8_lossy(path).into_owned());
            }
        }
    }
    Ok(found)
}

/// `paths` cut into runs of at most [`ATTR_BYTES`] of command line each; a
/// path past the budget on its own still goes, alone.
fn batches(paths: &[String]) -> impl Iterator<Item = &[String]> {
    let mut rest = paths;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let mut bytes = 0;
        let take = rest
            .iter()
            .take_while(|p| {
                bytes += p.len() + 1;
                bytes <= ATTR_BYTES
            })
            .count()
            .max(1);
        let (batch, later) = rest.split_at(take);
        rest = later;
        Some(batch)
    })
}

/// The files a `reset --hard` onto `rev` writes through the `lfs` filter
/// ([`Press::HardReset`]), by `rev`'s own attributes: git checks the files
/// out by the index it is writing, so a commit from before the files went
/// to LFS writes them whole, and one after writes them through it.
///
/// git writes a path `rev` holds where the index differs from it, or the
/// working tree from the index — the paths `diff-index` lists against `rev`
/// by any letter but `A` (a path only this side has, which the reset
/// deletes). Read off the index's stat data, as the reset reads it: no
/// content is read, and a file touched but not changed is listed, which
/// the reset writes again too. Measured on 2.55 in
/// `tests/it/lfs_integration.rs`'s `periodic`.
pub async fn smudged_by_reset(
    executor: &GitExecutor,
    workdir: &Path,
    rev: &str,
    cancel: &CancellationToken,
) -> Result<Vec<String>, GitError> {
    let cmd = GitCommand::new().cwd(workdir).args([
        "diff-index",
        "--name-only",
        "-z",
        "--no-renames",
        "--diff-filter=DMT",
        "--end-of-options",
        rev,
        "--",
    ]);
    let out = executor.run(cmd, cancel).await?;
    let written: Vec<String> = out
        .stdout
        .split(|b| *b == 0)
        .filter(|path| !path.is_empty())
        .map(|path| String::from_utf8_lossy(path).into_owned())
        .collect();
    if written.is_empty() {
        return Ok(written);
    }
    filtered_by(executor, workdir, Some(rev), &written, cancel).await
}

/// Whether `filter.lfs.required` is set — what `git lfs install` writes.
/// It decides what `git add` does with a file the filter cannot clean
/// (gitattributes(5)): refuse it where the filter is required, take it
/// whole where it is not. So it is the one way a pending file that needs
/// Git LFS cannot be copied by a discard (`discards::copy`).
///
/// A value git cannot read as a boolean answers false here (the read exits
/// 128); git itself dies on it in every command that cleans or smudges a
/// file — `add` and `restore` alike — whatever the attributes say.
///
/// A required filter that cannot run stops `git status` itself
/// (`clean filter 'lfs' failed`) wherever git has to clean an entry again
/// to read the tree — a racy entry, a rename. Measured in
/// `tests/it/lfs_integration.rs`.
pub async fn required(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let cmd = GitCommand::new().cwd(workdir).answers_by_code(1).args([
        "config",
        "--type=bool",
        "--get",
        "filter.lfs.required",
    ]);
    let out = executor.run_unchecked(cmd, cancel).await?;
    Ok(out.code == 0 && out.stdout.trim_ascii() == b"true")
}

/// Whether git can run Git LFS here: `git lfs version` answers, where a
/// missing one is git's `'lfs' is not a git command` and exit 1 — an
/// answer, hence `answers_by_code(1)`; without it every tick that asks
/// would log a failure.
///
/// Any other exit is no better — an LFS that cannot say its version will
/// not clean a file either. A cancel or a git that did not start is an
/// error: nothing was learned about LFS.
///
/// The session tests mock this (`mock_runs`); mry copies what a mock
/// matches on, so the borrowed arguments are skipped.
#[mry::mry(skip_args(GitExecutor, Path, CancellationToken))]
pub async fn runs(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .answers_by_code(1)
        .args(["lfs", "version"]);
    Ok(executor.run_unchecked(cmd, cancel).await?.code == 0)
}

#[cfg(test)]
mod tests {
    use tokio_util::sync::CancellationToken;

    use super::{required, stages_content};
    use crate::status::StatusItem;

    /// `filter.lfs.required` is read as git reads a boolean (`--type=bool`),
    /// so every spelling of false is false here. Git alone reads the type,
    /// so the command line is where it is pinned; what it makes of each
    /// spelling is `lfs_integration::periodic`'s.
    #[tokio::test]
    async fn the_required_flag_is_read_as_a_boolean() {
        let (exec, asked) = crate::refusing::git();
        let cancel = CancellationToken::new();
        required(&exec, &crate::refusing::nowhere(), &cancel)
            .await
            .expect_err("there is no git here to read with");
        assert_eq!(
            asked.displays(),
            ["git config --type=bool --get filter.lfs.required"]
        );
    }

    fn tracked(staged: char, unstaged: char) -> StatusItem {
        StatusItem::Tracked {
            staged,
            unstaged,
            path: "a.psd".to_string(),
            orig_path: None,
        }
    }

    fn unmerged(ours: char, theirs: char) -> StatusItem {
        StatusItem::Unmerged {
            ours,
            theirs,
            path: "c.psd".to_string(),
        }
    }

    /// Only the working tree's side is read: what is staged, renamed or
    /// removed is past the filter, and a new file, a change not staged
    /// yet and a conflict still to be resolved are before it.
    #[test]
    fn only_content_the_working_tree_has_to_stage_passes_the_filter() {
        for past in [
            tracked('M', '.'),
            tracked('A', '.'),
            tracked('R', '.'),
            tracked('C', '.'),
            tracked('T', '.'),
            tracked('D', '.'),
            tracked('.', 'D'),
            tracked('A', 'D'),
            unmerged('D', 'D'),
        ] {
            assert!(!stages_content(&past), "{past:?}");
        }
        for before in [
            tracked('.', 'M'),
            tracked('M', 'M'),
            tracked('A', 'M'),
            tracked('R', 'M'),
            tracked('.', 'T'),
            StatusItem::Untracked {
                path: "b.psd".to_string(),
            },
            unmerged('U', 'U'),
            unmerged('A', 'A'),
            unmerged('D', 'U'),
            unmerged('U', 'D'),
        ] {
            assert!(stages_content(&before), "{before:?}");
        }
    }

    /// Each press against the entries it reaches, as git answered over a
    /// required filter that cannot run (`tests/it/lfs_integration.rs`'s
    /// `periodic` holds the same table against real git): `S`tage,
    /// `U`nstage, `W` (discard of the unstaged side), `I` (discard of the
    /// staged side), `H`ard reset — its copy, whatever the commit — and
    /// s`T`ash: the letters the press runs the filter on.
    #[test]
    fn each_press_runs_the_filter_where_git_was_seen_to_fail() {
        use super::{Press, runs_on};
        let presses = [
            ('S', Press::Stage),
            ('U', Press::Unstage),
            ('W', Press::DiscardUnstaged),
            ('I', Press::DiscardStaged),
            ('H', Press::HardReset),
            ('T', Press::Stash),
        ];
        let untracked = StatusItem::Untracked {
            path: "u.psd".to_string(),
        };
        for (item, fails) in [
            (tracked('.', 'M'), "SWHT"),
            (tracked('.', 'D'), "WT"),
            (tracked('M', '.'), "UIT"),
            (tracked('M', 'M'), "SUWIHT"),
            (tracked('M', 'D'), "WIT"),
            (tracked('A', '.'), ""),
            (tracked('A', 'M'), "SWHT"),
            (tracked('D', '.'), "IT"),
            (tracked('R', '.'), "IT"),
            (untracked, "ST"),
            (unmerged('U', 'U'), "SHT"),
            (unmerged('U', 'A'), "SHT"),
            (unmerged('D', 'D'), ""),
        ] {
            let said: String = presses
                .iter()
                .filter(|(_, press)| runs_on(*press, &item).next().is_some())
                .map(|(letter, _)| *letter)
                .collect();
            assert_eq!(said, fails, "{item:?}");
        }
    }

    /// HEAD's content goes back to a staged rename by its old name; what
    /// the tree has to stage is under the new one.
    #[test]
    fn a_rename_is_put_back_by_its_old_name_and_staged_by_its_new() {
        use super::{Press, runs_on};
        fn paths(press: Press, item: &StatusItem) -> Vec<&str> {
            runs_on(press, item).collect()
        }
        let renamed = |unstaged| StatusItem::Tracked {
            staged: 'R',
            unstaged,
            path: "new.psd".to_string(),
            orig_path: Some("old.psd".to_string()),
        };
        assert_eq!(paths(Press::HardReset, &renamed('M')), ["new.psd"]);
        assert_eq!(paths(Press::DiscardStaged, &renamed('.')), ["old.psd"]);
        assert_eq!(paths(Press::Stash, &renamed('M')), ["new.psd", "old.psd"]);
        assert_eq!(paths(Press::DiscardUnstaged, &renamed('M')), ["new.psd"]);
    }
}
