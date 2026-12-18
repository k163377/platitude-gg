//! The first rule a name breaks for the ref a name box makes — git's for
//! every ref name ([`crate::tag::ref_format_fault`]), what git turns down
//! of a branch or a tag besides, and where the refs are files what the
//! system's disk cannot keep ([`crate::ref_files`]). Pure, as a box asks it
//! on every keystroke; `tests/it/rename_integration.rs`,
//! `tests/it/worktree_add.rs` and `tests/it/ref_files_integration.rs` hold
//! it to real git.

use crate::ref_files::{self, PathLimit, System, Under};
use crate::repo::RefStore;
use crate::tag::{NameFault, ref_format_fault};

/// The ref a box names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefKind<'a> {
    /// A new branch, a branch's rename, a new worktree's branch.
    Branch,
    Tag,
    /// A new remote: every part of its name a folder its tracking
    /// branches go under.
    Remote,
    /// A remote branch's rename: git pushes the name as a branch over
    /// there, and keeps it here as `refs/remotes/<remote>/<name>`.
    Tracking {
        remote: &'a str,
    },
}

/// Why a box turns a name down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal<'a> {
    /// One of `check-ref-format`'s rules. A remote's name may end with
    /// `.`: git checks it as `refs/remotes/<name>/test`.
    Format(NameFault),
    /// A branch or a tag opening with `-`, which git reads as an option
    /// (`git remote add --end-of-options` takes it).
    LeadingDash,
    /// A branch or a tag called `HEAD` (2.55's `check_tag_ref`; 2.43
    /// still makes `refs/tags/HEAD`, which every revision read steps past).
    Head,
    /// What the system's disk cannot keep ([`ref_files::fault`]).
    System(ref_files::Fault<'a>),
    /// A whole path past Git for Windows' limit
    /// ([`ref_files::path_too_long`]).
    Path,
}

/// The first rule `name` breaks for `kind`, `None` where git and the disk
/// take it. The system's rules only where `store` keeps refs as files;
/// `path_limit` where Git for Windows draws one. A part too long for the
/// disk inside a path too long for Windows is said as the path, which
/// binds first: no part under it fits in a path of 259.
pub fn refusal<'a>(
    kind: RefKind<'_>,
    name: &'a str,
    store: RefStore,
    path_limit: Option<PathLimit>,
) -> Option<Refusal<'a>> {
    let a_ref = kind != RefKind::Remote;
    if let Some(fault) = ref_format_fault(name).filter(|f| a_ref || *f != NameFault::DotEnd) {
        return Some(Refusal::Format(fault));
    }
    if a_ref && crate::branch::reads_as_option(name) {
        return Some(Refusal::LeadingDash);
    }
    if a_ref && name == "HEAD" {
        return Some(Refusal::Head);
    }
    if store != RefStore::Files {
        return None;
    }
    let too_long = path_limit.is_some_and(|limit| match kind {
        RefKind::Branch => ref_files::path_too_long(name, Under::Heads, limit),
        RefKind::Tag => ref_files::path_too_long(name, Under::Tags, limit),
        RefKind::Remote => ref_files::path_too_long(name, Under::Remotes, limit),
        RefKind::Tracking { remote } => {
            ref_files::path_too_long(&format!("{remote}/{name}"), Under::Tracking, limit)
        }
    });
    match ref_files::fault(name, System::HERE, a_ref) {
        Some(ref_files::Fault::Long { .. }) if too_long => Some(Refusal::Path),
        Some(fault) => Some(Refusal::System(fault)),
        None => too_long.then_some(Refusal::Path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ref_files::Logged;

    const FILES: RefStore = RefStore::Files;

    /// git's rules first, then the dash and `HEAD` of a branch or a tag;
    /// a remote's name may end with a dot and open with a dash.
    #[test]
    fn gits_rules_come_first_and_the_branch_ones_only_for_a_branch_or_a_tag() {
        let said = |kind, name| refusal(kind, name, RefStore::Reftable, None);
        assert_eq!(
            said(RefKind::Branch, "a b"),
            Some(Refusal::Format(NameFault::Space))
        );
        assert_eq!(said(RefKind::Tag, "-x"), Some(Refusal::LeadingDash));
        assert_eq!(said(RefKind::Branch, "HEAD"), Some(Refusal::Head));
        assert_eq!(said(RefKind::Remote, "-x"), None);
        assert_eq!(said(RefKind::Remote, "HEAD"), None);
        assert_eq!(said(RefKind::Remote, "x."), None);
        assert_eq!(
            said(RefKind::Branch, "x."),
            Some(Refusal::Format(NameFault::DotEnd))
        );
    }

    /// A reftable keeps whatever git takes; files add the system's rules.
    #[test]
    fn the_systems_rules_are_asked_only_where_the_refs_are_files() {
        let long = "a".repeat(251);
        assert_eq!(
            refusal(RefKind::Branch, &long, RefStore::Reftable, None),
            None
        );
        assert!(matches!(
            refusal(RefKind::Branch, &long, FILES, None),
            Some(Refusal::System(ref_files::Fault::Long { .. }))
        ));
    }

    /// Past Git for Windows' whole path, the path is what is said — a part
    /// too long by itself too.
    #[test]
    fn a_path_too_long_is_said_before_a_part_too_long() {
        let limit = Some(PathLimit {
            common: 60,
            logged: Logged::Branches,
        });
        assert_eq!(
            refusal(RefKind::Branch, &"b".repeat(183), FILES, limit),
            Some(Refusal::Path)
        );
        assert_eq!(
            refusal(RefKind::Branch, &"b".repeat(251), FILES, limit),
            Some(Refusal::Path)
        );
        assert_eq!(
            refusal(RefKind::Branch, &"b".repeat(182), FILES, limit),
            None
        );
        // A remote branch's rename is kept as `refs/remotes/<remote>/<name>`:
        // 60 + "/refs/remotes/" 14 + "origin/" 7 + 173 + ".lock" 5 = 259.
        let tracking = RefKind::Tracking { remote: "origin" };
        assert_eq!(refusal(tracking, &"b".repeat(173), FILES, limit), None);
        assert_eq!(
            refusal(tracking, &"b".repeat(174), FILES, limit),
            Some(Refusal::Path)
        );
    }
}
