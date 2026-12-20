//! Tag names.
//!
//! git has no tag rename. [`rename`] never rewrites the object, so an
//! annotated or signed tag keeps its message, tagger and signature; the
//! name recorded *inside* it stays the old one (re-creating the tag would
//! lose the rest). Done without a question: what it points at stays, and
//! only the old name goes.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::process::{GitCommand, GitExecutor};

/// Whether names `from` and `to` differ only in the letters' case: what
/// [`rename`] refuses of a tag where the refs are files, and what a name box
/// asks before the press — a tag's of its own name, a new remote's of each
/// one there.
pub fn changes_case_only(from: &str, to: &str) -> bool {
    from != to && from.to_lowercase() == to.to_lowercase()
}

/// Points `to` at whatever `from` names, then deletes `from`.
///
/// Left to git to refuse when `to` exists: overwriting a tag silently is
/// how a release mark ends up somewhere else. If that first step fails,
/// the old tag is untouched.
///
/// A case-only rename is refused outright where the refs are files
/// (`store`): on a case-insensitive disk with the tag packed (normal after
/// a clone) the new loose ref's file collides with the old name, and the
/// delete then removes both with every command exiting 0. Refused on every
/// disk, since the same repository may be opened from either kind. A
/// reftable keeps the two names apart (measured, 2.55.windows.3).
pub async fn rename(
    executor: &GitExecutor,
    workdir: &Path,
    from: &str,
    to: &str,
    store: crate::repo::RefStore,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    if store == crate::repo::RefStore::Files && changes_case_only(from, to) {
        return Err(GitError::Rejected {
            message: format!(
                "renaming {from} to {to} changes only letter case, which \
                 deletes both names on a case-insensitive disk"
            ),
        });
    }
    // The two halves report differently (デザイン規約 §答えの要らない報せ):
    // a refused create has moved nothing, so the name box can still answer
    // it; a failed delete leaves both names, a half-done rename.
    //
    // The old name is read as a tag: a short one gone since the press
    // resolves to a branch of the same name, and the new tag would mark
    // the branch's commit.
    let create = GitCommand::new().cwd(workdir).args([
        "tag",
        "--end-of-options",
        to,
        &format!("refs/tags/{from}"),
    ]);
    let command = create.describe();
    let out = executor.run_unchecked(create, cancel).await?;
    if out.code != 0 {
        return Err(crate::report::rename_refused(from, command, &out));
    }
    // git names a lock its delete met, in either ref store.
    delete(executor, workdir, from, cancel)
        .await
        .map_err(|error| {
            if error.report().is_some() {
                return error;
            }
            crate::report::half_renamed(from, error)
        })
}

/// Puts a lightweight tag `name` on `commit` (anything git resolves;
/// empty means HEAD). No `--force`, for [`rename`]'s reason. Lightweight
/// only: an annotated (`-a`) or signed (`-s`) tag needs a message box,
/// which the one name field cannot hold.
pub async fn create(
    executor: &GitExecutor,
    workdir: &Path,
    name: &str,
    commit: &str,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let mut cmd = GitCommand::new()
        .cwd(workdir)
        .args(["tag", "--end-of-options", name]);
    if !commit.is_empty() {
        cmd = cmd.arg(commit);
    }
    executor.run(cmd, cancel).await.map(drop)
}

/// Deletes a tag name; what it marked stays in the repository.
pub async fn delete(
    executor: &GitExecutor,
    workdir: &Path,
    name: &str,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["tag", "--delete", "--end-of-options", name]);
    executor.run(cmd, cancel).await.map(drop)
}

/// The first of `git check-ref-format`'s rules for `refs/heads/<name>`
/// (the same for tags) that `name` breaks — what a name box says under it,
/// so the reader sees what to change rather than that something is wrong.
/// The format alone: a box asks [`crate::ref_name::refusal`], which adds
/// what git turns down of a branch or a tag and what the disk cannot keep.
/// `tests/it/rename_integration.rs` holds it to real git.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameFault {
    Empty,
    /// An ASCII control character or DEL.
    Control,
    Space,
    /// One of `~ ^ : ? * [ \`.
    Char(char),
    DotDot,
    AtBrace,
    DoubleSlash,
    SlashStart,
    SlashEnd,
    /// The name opens with `.` (`first`), or a part after a `/` does.
    DotStart {
        first: bool,
    },
    /// The name ends `.lock` (`last`), or a part before a `/` does.
    LockEnd {
        last: bool,
    },
    DotEnd,
}

/// Which rule `name` breaks, `None` where git takes it as a ref name. The
/// characters first, then the whole-name rules a per-part walk cannot see,
/// then each part's.
pub fn ref_format_fault(name: &str) -> Option<NameFault> {
    if name.is_empty() {
        return Some(NameFault::Empty);
    }
    if name.chars().any(|c| c.is_ascii_control() || c == '\u{7f}') {
        return Some(NameFault::Control);
    }
    if name.contains(' ') {
        return Some(NameFault::Space);
    }
    if let Some(c) = name
        .chars()
        .find(|c| matches!(c, '~' | '^' | ':' | '?' | '*' | '[' | '\\'))
    {
        return Some(NameFault::Char(c));
    }
    let whole = [
        ("..", NameFault::DotDot),
        ("@{", NameFault::AtBrace),
        ("//", NameFault::DoubleSlash),
    ];
    if let Some((_, fault)) = whole.into_iter().find(|(text, _)| name.contains(text)) {
        return Some(fault);
    }
    if name.starts_with('/') {
        return Some(NameFault::SlashStart);
    }
    if name.ends_with('/') {
        return Some(NameFault::SlashEnd);
    }
    let parts: Vec<&str> = name.split('/').collect();
    for (at, part) in parts.iter().enumerate() {
        if part.starts_with('.') {
            return Some(NameFault::DotStart { first: at == 0 });
        }
        if part.ends_with(".lock") {
            return Some(NameFault::LockEnd {
                last: at + 1 == parts.len(),
            });
        }
    }
    name.ends_with('.').then_some(NameFault::DotEnd)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refusing;

    /// `--end-of-options` ahead of the name on every tag command: a name
    /// starting with a dash reaches git as a name, never as an option.
    /// Git alone reads the marker, so the command line is where it is
    /// pinned; its refusal of such a name is `tag_integration::periodic`'s.
    #[tokio::test]
    async fn every_tag_command_ends_its_options_before_the_name() {
        let (exec, asked) = refusing::git();
        let cancel = CancellationToken::new();
        let nowhere = refusing::nowhere();
        create(&exec, &nowhere, "-dash", "", &cancel)
            .await
            .expect_err("there is no git here to tag with");
        create(&exec, &nowhere, "v1", "0123abcd", &cancel)
            .await
            .expect_err("there is no git here to tag with");
        delete(&exec, &nowhere, "-dash", &cancel)
            .await
            .expect_err("there is no git here to delete with");
        assert_eq!(
            asked.displays(),
            [
                "git tag --end-of-options -dash",
                "git tag --end-of-options v1 0123abcd",
                "git tag --delete --end-of-options -dash",
            ]
        );
    }

    /// The executor cannot run anything and the repository is not there,
    /// so a rename that reached for git would fail on the spawn rather
    /// than come back as this refusal.
    #[tokio::test]
    async fn a_case_only_rename_is_refused_without_asking_git() {
        let (exec, asked) = refusing::git();

        rename(
            &exec,
            &refusing::nowhere(),
            "v1.0",
            "V1.0",
            crate::repo::RefStore::Files,
            &CancellationToken::new(),
        )
        .await
        .expect_err("a case-only rename is refused");

        assert_eq!(asked.count(), 0, "nothing was asked of git");
    }

    /// Only what cannot reach `check-ref-format` through an argv; the rest
    /// is pinned against real git in
    /// `rename_integration::the_name_rules_are_the_ones_git_applies`.
    #[test]
    fn control_characters_are_refused_without_asking_git() {
        for name in ["new\nline", "bell\u{7}", "del\u{7f}"] {
            assert_eq!(ref_format_fault(name), Some(NameFault::Control), "{name:?}");
        }
    }

    /// The rule a name box says is the first a reader would change: the
    /// characters, then the whole name, then each part.
    #[test]
    fn a_turned_down_name_is_told_by_the_rule_it_breaks() {
        let cases = [
            ("", NameFault::Empty),
            ("bell\u{7}", NameFault::Control),
            ("my remote", NameFault::Space),
            ("a:b", NameFault::Char(':')),
            ("x~1 y", NameFault::Space),
            ("a..b", NameFault::DotDot),
            ("at@{0}", NameFault::AtBrace),
            ("a//b", NameFault::DoubleSlash),
            ("/a", NameFault::SlashStart),
            ("a/", NameFault::SlashEnd),
            (".hidden", NameFault::DotStart { first: true }),
            ("dir/.hidden", NameFault::DotStart { first: false }),
            ("name.lock", NameFault::LockEnd { last: true }),
            ("a.lock/b", NameFault::LockEnd { last: false }),
            ("ends.", NameFault::DotEnd),
        ];
        for (name, fault) in cases {
            assert_eq!(ref_format_fault(name), Some(fault), "{name:?}");
        }
        for name in ["main", "a/b", "日本語", "-x", "HEAD", "v1.0"] {
            assert_eq!(ref_format_fault(name), None, "{name:?}");
        }
    }
}
