//! The marks: where a plain `git push` goes when configuration decides
//! it, and which remote this repository calls origin — reading them,
//! setting the repository's, and clearing it.
//!
//! How git treats `remote.pushDefault` (measured on git 2.55): a push
//! resolves `branch.<n>.pushRemote`, then `remote.pushDefault`, then
//! `branch.<n>.remote` (`super::push_spec`), so with the mark set a branch
//! tracking `origin/main` sends its same-named refspec to the marked
//! remote. A name that is no remote is taken for a URL (`'nope' does not
//! appear to be a git repository`). An empty local value does not cancel
//! a global one — the push fails with `No configured push destination.` —
//! so git has no way to drop the mark for one repository. `git remote
//! rename` / `remove` carry the local `pushDefault` / `pushRemote` along
//! but only warn about the global ones and leave them. `@{push}` /
//! `%(push:short)` cannot be relied on: under the default
//! `push.default=simple` a triangular setup answers `cannot resolve
//! 'simple' push to a single destination` or nothing (they answer under
//! `push.default=current`), so the application resolves the destination
//! itself.
//!
//! `--get-regexp` hands the keys back lower-cased (`remote.pushdefault`),
//! which is what the parsers here match; the remotes listing's
//! `^remote\..*\.(url|pushurl|fetch)$` never takes the mark for a remote.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::config;
use crate::error::GitError;
use crate::process::{GitCommand, GitExecutor};

/// The remote a push goes to when no branch says otherwise
/// (`remote.pushDefault`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PushDefault {
    /// The remote it names. git does not check that one exists: an unknown
    /// name is taken for a URL and the push fails at the connection.
    pub remote: String,
    /// Whether this repository's own config says so.
    ///
    /// A value from any other level cannot be cleared from here: git has no
    /// local "unset" (an empty local value means "no destination" and a
    /// plain push fails), so marking another remote is the only move.
    pub local: bool,
}

impl PushDefault {
    fn at(scope: &str, remote: &str) -> Self {
        Self {
            remote: remote.to_string(),
            local: scope == "local",
        }
    }
}

/// The keys `Mark as origin` writes ([`mark_origin`]), as this repository
/// reads them.
///
/// Two because the role answers two questions in git: where a push goes
/// (`remote.pushDefault`) and which remote `git switch <name>` takes a
/// name carried by several from (`checkout.defaultRemote`). Read as two
/// because `git remote rename` / `remove` update only
/// `remote.pushDefault`, so a remote can hold one without the other.
///
/// Both keys, written together (user decision — ask before changing).
/// Without `checkout.defaultRemote`, `git switch topic` with `topic` on
/// two remotes fails `fatal: 'topic' matched multiple (2) remote tracking
/// branches` (exit 128); with it, it answers `set up to track
/// 'fork/topic'`. Only a remote both keys name is marked (the app's
/// `RepoTab.markedOrigin`). The badge, the default destination and the
/// status tick follow `remote.pushDefault` alone, which every tick reads;
/// a `checkout.defaultRemote` rewritten in the global config shows at the
/// next write or ref move. Pinned by `push_default_integration::periodic`
/// (stage 3).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct OriginMarks {
    /// The push's, with the level that set it.
    pub push_default: Option<PushDefault>,
    /// The remote `checkout.defaultRemote` names. Its level is not kept:
    /// all it decides here is whether marking that remote still has
    /// anything to write.
    pub checkout_default: Option<String>,
}

/// One branch's own push mark, `branch.<branch>.pushRemote`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BranchPushRemote {
    pub branch: String,
    pub remote: String,
}

/// The marks the remotes read keeps (`super::Remotes::marks`): the
/// [`OriginMarks`], and every branch's own push mark, in branch name order
/// — what a menu on a branch the worktree is not on weighs where its push
/// goes by (`session::RefsSnapshot::branch_push`). The branch the worktree
/// is on has its mark here too, but its push weighs the one every status
/// tick reads fresh ([`push_marks`]). A row's press sends by these beside
/// what the refs listing read the branch tracking
/// (`session::RefsSnapshot::branch_push_spec`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct KeptMarks {
    pub origin: OriginMarks,
    pub branch_push_remotes: Vec<BranchPushRemote>,
}

impl KeptMarks {
    /// Which way `branch`'s push is marked: its own mark, then the
    /// repository's.
    pub fn marked(&self, branch: &str) -> super::Marked<'_> {
        let own = self
            .branch_push_remotes
            .binary_search_by(|mark| mark.branch.as_str().cmp(branch))
            .ok()
            .and_then(|at| self.branch_push_remotes.get(at))
            .map(|mark| mark.remote.as_str());
        super::Marked::of(
            own,
            self.origin
                .push_default
                .as_ref()
                .map(|marked| marked.remote.as_str()),
        )
    }

    /// Whether any mark points a push anywhere — the repository's, or a
    /// branch's own. With none, every push goes where its upstream is.
    pub fn marks_any_push(&self) -> bool {
        self.origin.push_default.is_some() || !self.branch_push_remotes.is_empty()
    }
}

/// Reads every [`KeptMarks`] key with one `--get-regexp`, and which level
/// set the push's.
///
/// A key with no remote name behind it (`remote.pushDefault=`) answers
/// `None`: there is nothing to point at, and git refuses the push itself.
pub async fn kept_marks(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<KeptMarks, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        // Exit 1: no key is set.
        .answers_by_code(1)
        .args([
            "config",
            "-z",
            "--show-scope",
            "--get-regexp",
            r"^(remote\.pushdefault|checkout\.defaultremote|branch\..+\.pushremote)$",
        ]);
    let out = executor.run_unchecked(cmd, cancel).await?;
    match out.code {
        0 => Ok(KeptMarks {
            origin: parse_origin_marks(&out.stdout),
            branch_push_remotes: parse_branch_push_remotes(&out.stdout),
        }),
        1 => Ok(KeptMarks::default()),
        code => Err(GitError::Failed {
            command: "git config --get-regexp remote.pushDefault checkout.defaultRemote \
                      branch.*.pushRemote"
                .to_string(),
            code,
            stderr: out.failure_message(),
        }),
    }
}

fn parse_origin_marks(bytes: &[u8]) -> OriginMarks {
    let mut marks = OriginMarks::default();
    each_scoped_record(bytes, |scope, key, value| match key {
        "remote.pushdefault" => {
            marks.push_default = value.map(|remote| PushDefault::at(scope, remote));
        }
        "checkout.defaultremote" => marks.checkout_default = value.map(str::to_string),
        _ => {}
    });
    marks
}

/// The `branch.<branch>.pushremote` records of a [`kept_marks`] answer, the
/// last per branch (a bare or empty one unsets it), in branch name order.
/// The key keeps the branch name as written, dots and all: the variable is
/// the last segment.
fn parse_branch_push_remotes(bytes: &[u8]) -> Vec<BranchPushRemote> {
    let mut by_branch = std::collections::BTreeMap::new();
    each_scoped_record(bytes, |_, key, value| {
        if let Some(branch) = key
            .strip_prefix("branch.")
            .and_then(|rest| rest.strip_suffix(".pushremote"))
            .filter(|branch| !branch.is_empty())
        {
            by_branch.insert(branch.to_string(), value.map(str::to_string));
        }
    });
    by_branch
        .into_iter()
        .filter_map(|(branch, remote)| {
            Some(BranchPushRemote {
                branch,
                remote: remote?,
            })
        })
        .collect()
}

/// Walks a `-z --show-scope --get-regexp` answer: `<scope>\0<key>\n<value>\0`
/// per record, levels lowest first, so the last record per key is the
/// effective value.
///
/// An empty or blank value, and a bare key (a record with no newline),
/// come through as `None` and still override a level below.
fn each_scoped_record(bytes: &[u8], mut each: impl FnMut(&str, &str, Option<&str>)) {
    let mut fields = bytes
        .split(|b| *b == 0)
        .filter(|field| !field.is_empty())
        .map(String::from_utf8_lossy);
    while let (Some(scope), Some(record)) = (fields.next(), fields.next()) {
        // The separating newline is inside the record.
        let (key, value) = match record.as_ref().split_once('\n') {
            Some((key, value)) => (key, Some(value)),
            None => (record.as_ref(), None),
        };
        each(
            &scope,
            key,
            value.map(str::trim).filter(|value| !value.is_empty()),
        );
    }
}

/// Every key a push of the branch is resolved from: the branch's own
/// `branch.<branch>.pushRemote`, the repository's [`PushDefault`] beside
/// it, what the branch tracks (`branch.<branch>.remote` / `.merge`), and
/// the fetch refspecs that name the tracking ref of that.
///
/// The status tick's reader of one branch's keys, which the toolbar draws
/// its push from and its press sends by ([`Self::status_push`],
/// [`super::StatusPush::send_keys`], [`super::push_spec`]); the refs
/// listing reads every other branch's (`refs::REFS_FORMAT_ARG`,
/// `session::RefsSnapshot::branch_push_spec`). Both decide through the one
/// [`super::push_spec`]: a second spelling, in another layer, lets a fork
/// workflow's label name a remote the push never goes to. The marks' order
/// is read once ([`Self::marked`]), which the send matches on and the
/// label's route weighs ([`Self::status_push`]); how the two then name the
/// destination is held together by a test (the route's module doc). Every
/// branch's own mark at once is [`kept_marks`]'s. Net:
/// `push_default_integration`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PushMarks {
    /// The branch's own mark, which beats every other (order:
    /// [`super::push_spec`]). `None` where unset.
    pub push_remote: Option<String>,
    /// The repository's mark, with the level that set it.
    pub push_default: Option<PushDefault>,
    /// `branch.<branch>.remote`: the remote the branch tracks.
    pub tracks: Option<String>,
    /// `branch.<branch>.merge`: the branch it tracks there, as a full ref.
    /// The first of several, as git takes it (the rest are an octopus
    /// pull's).
    pub merge: Option<String>,
    /// Every remote's `remote.<name>.fetch` refspecs, by remote, in the
    /// order git reads them: what maps `merge` to its tracking ref
    /// ([`Self::upstream_name`]).
    pub fetch: Vec<(String, String)>,
}

impl PushMarks {
    /// Which way the two marks point the push, the branch's own first.
    pub fn marked(&self) -> super::Marked<'_> {
        super::Marked::of(
            self.push_remote.as_deref(),
            self.push_default
                .as_ref()
                .map(|marked| marked.remote.as_str()),
        )
    }

    /// What a status carries of these keys ([`super::StatusPush`]): both
    /// marks, and what the branch tracks — whether the upstream is a branch
    /// here among it, which configuration alone says
    /// ([`Self::upstream_is_here`]). The counts over there are the tick's
    /// to add, where the route it gives ([`super::StatusPush::route`]) says
    /// they speak.
    pub fn status_push(&self) -> super::StatusPush {
        super::StatusPush {
            push_remote: self.push_remote.clone(),
            push_default: self
                .push_default
                .as_ref()
                .map(|marked| marked.remote.clone()),
            upstream_keys: super::UpstreamKeys {
                remote: self.tracks.clone(),
                merge: self.merge.clone(),
            },
            track: None,
        }
    }

    /// Whether the branch is measured against a branch here
    /// (`branch.<branch>.remote = .`, git's local repository) — which no
    /// name tells: `git status` shortens a branch here called
    /// `origin/main` to just that.
    pub fn upstream_is_here(&self) -> bool {
        self.tracks.as_deref() == Some(super::route::THIS_REPOSITORY)
    }

    /// The upstream as the remote branches are listed — `merge` mapped
    /// through the tracked remote's fetch refspecs as git maps it
    /// (`origin/main`, or `origin/pr/12` for `refs/pull/12/head` under
    /// `+refs/pull/*/head:refs/remotes/origin/pr/*`) — or a branch here by
    /// its own name. `None` where the keys name none, where it maps outside
    /// `refs/remotes/`, or where a branch here's merge is no branch: git's
    /// own name for it stands there.
    ///
    /// Outside `refs/remotes/` (`+refs/heads/*:refs/mirror/origin/*`) that
    /// name is the tracking ref's (`mirror/origin/main`). With no mark set
    /// it is what the toolbar then says a push goes to, while the send goes
    /// to the tracked remote's branch (`origin`, `main`:
    /// [`super::push_spec`]); with a mark on that remote the name is cut as
    /// another remote's, so the push reads as going elsewhere with nothing
    /// counted ([`super::PushStanding::Elsewhere`]). Exceptional, and left
    /// as it is — no second name is carried for it (user decision — ask
    /// before changing).
    ///
    /// Not `git status`'s name for it, which is shortened against what else
    /// is here: beside a branch here called `origin/main`, origin's own
    /// `main` comes out as `remotes/origin/main`.
    pub fn upstream_name(&self) -> Option<String> {
        let (tracks, merge) = (self.tracks.as_deref()?, self.merge.as_deref()?);
        if self.upstream_is_here() {
            return merge.strip_prefix("refs/heads/").map(str::to_string);
        }
        let refspecs = self
            .fetch
            .iter()
            .filter(|(remote, _)| remote == tracks)
            .map(|(_, refspec)| refspec.as_str());
        super::refspec::fetched_into(refspecs, merge)?
            .strip_prefix("refs/remotes/")
            .map(str::to_string)
    }
}

/// Reads every [`PushMarks`] key with one `--get-regexp` over the exact
/// keys, at the moment of asking — a terminal can move any of them
/// between two of this application's reads.
///
/// Keys arrive with section and variable lower-cased and the branch name
/// as written. The branch name is escaped into the regex
/// (`config::regexp_literal`): unescaped, `wip.v2+x` picks up
/// `wipAv22x`'s keys. A key set at several levels answers with its last
/// record, as `--get` does — but for the multi-valued two, kept as git
/// keeps them: every fetch refspec in order, and the first merge.
///
/// The session tests mock this (`mock_push_marks`); mry copies what a mock
/// matches on, so the borrowed arguments are skipped.
#[mry::mry(skip_args(GitExecutor, Path, str, CancellationToken))]
pub async fn push_marks(
    executor: &GitExecutor,
    workdir: &Path,
    branch: &str,
    cancel: &CancellationToken,
) -> Result<PushMarks, GitError> {
    let pattern = format!(
        r"^(branch\.{}\.(pushremote|remote|merge)|remote\.pushdefault|remote\..+\.fetch)$",
        config::regexp_literal(branch)
    );
    let cmd = GitCommand::new()
        .cwd(workdir)
        .answers_by_code(1)
        .args(["config", "-z", "--show-scope", "--get-regexp"])
        .arg(pattern);
    let out = executor.run_unchecked(cmd, cancel).await?;
    match out.code {
        0 => Ok(parse_push_marks(branch, &out.stdout)),
        1 => Ok(PushMarks::default()),
        // Only 1 is "unset"; anything else (an unreadable config) is a
        // failure: a push planned on a misread "unset" rewrites upstreams.
        code => Err(GitError::Failed {
            command: format!(
                "git config --get-regexp branch.{branch}.pushRemote/remote/merge \
                 remote.pushDefault remote.*.fetch"
            ),
            code,
            stderr: out.failure_message(),
        }),
    }
}

fn parse_push_marks(branch: &str, bytes: &[u8]) -> PushMarks {
    let mut marks = PushMarks::default();
    each_scoped_record(bytes, |scope, key, value| {
        if key == "remote.pushdefault" {
            marks.push_default = value.map(|remote| PushDefault::at(scope, remote));
            return;
        }
        if let Some(remote) = key
            .strip_prefix("remote.")
            .and_then(|rest| rest.strip_suffix(".fetch"))
        {
            if let Some(refspec) = value {
                marks.fetch.push((remote.to_string(), refspec.to_string()));
            }
            return;
        }
        let Some(variable) = key
            .strip_prefix("branch.")
            .and_then(|rest| rest.strip_prefix(branch))
            .and_then(|rest| rest.strip_prefix('.'))
        else {
            return;
        };
        let slot = match variable {
            "pushremote" => &mut marks.push_remote,
            "remote" => &mut marks.tracks,
            "merge" if marks.merge.is_some() => return,
            "merge" => &mut marks.merge,
            _ => return,
        };
        *slot = value.map(str::to_string);
    });
    marks
}

/// The [`OriginMarks`] keys in write and clear order: the push's first,
/// since the remote's row draws its badge from it. A half left by a failed
/// second call reads as a mark not wholly set, so the row still offers
/// marking, which finishes it.
const ORIGIN_KEYS: [&str; 2] = ["remote.pushDefault", "checkout.defaultRemote"];

/// Marks `name` as this repository's origin: `git config
/// remote.pushDefault <name>`, then `git config checkout.defaultRemote
/// <name>`.
///
/// The old spelling supports [`crate::version::MINIMUM_GIT`] (see
/// version.rs's unsupported forms), one key per process. The key ends
/// the options, so a remote named `-x` is taken as the value.
pub async fn mark_origin(
    executor: &GitExecutor,
    workdir: &Path,
    name: &str,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    for key in ORIGIN_KEYS {
        let cmd = GitCommand::new().cwd(workdir).args(["config", key, name]);
        executor.run(cmd, cancel).await?;
    }
    Ok(())
}

/// `git config --unset` on both [`OriginMarks`] keys.
///
/// Exit 5 (already unset) is the state asked for. Reaches only this
/// repository's config ([`PushDefault::local`]).
pub async fn clear_origin(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    for key in ORIGIN_KEYS {
        let cmd = GitCommand::new()
            .cwd(workdir)
            .answers_by_code(5)
            .args(["config", "--unset", key]);
        let out = executor.run_unchecked(cmd, cancel).await?;
        match out.code {
            0 | 5 => {}
            code => {
                return Err(GitError::Failed {
                    command: format!("git config --unset {key}"),
                    code,
                    stderr: out.failure_message(),
                });
            }
        }
    }
    Ok(())
}

/// `git config --local --fixed-value --unset checkout.defaultRemote
/// <name>`: the half of the origin mark a removed remote leaves behind
/// ([`super::remove`]). Only where the value is `name` itself — taken as
/// it is, not as a pattern, a dot in a remote's name included. Exit 5
/// (nothing here names it) is the state asked for.
pub(super) async fn unmark_checkout_default(
    executor: &GitExecutor,
    workdir: &Path,
    name: &str,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let key = "checkout.defaultRemote";
    let cmd = GitCommand::new().cwd(workdir).answers_by_code(5).args([
        "config",
        "--local",
        "--fixed-value",
        "--unset",
        key,
        name,
    ]);
    let out = executor.run_unchecked(cmd, cancel).await?;
    match out.code {
        0 | 5 => Ok(()),
        code => Err(GitError::Failed {
            command: format!("git config --local --fixed-value --unset {key} {name}"),
            code,
            stderr: out.failure_message(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixture recorded from git 2.55.
    #[test]
    fn the_origin_marks_name_their_remotes_and_the_push_level() {
        let read = parse_origin_marks(
            b"local\0remote.pushdefault\nfork\0local\0checkout.defaultremote\nfork\0",
        );
        let pushes = read.push_default.expect("a push mark");
        assert_eq!(pushes.remote, "fork");
        assert!(
            pushes.local,
            "the repository's own config can be unset here"
        );
        assert_eq!(read.checkout_default.as_deref(), Some("fork"));
    }

    #[test]
    fn a_push_default_from_anywhere_else_is_not_local() {
        for scope in ["global", "system", "worktree", "command"] {
            let bytes = format!("{scope}\0remote.pushdefault\nfork\0").into_bytes();
            let read = parse_origin_marks(&bytes).push_default.expect("a value");
            assert!(!read.local, "{scope} is not this repository's config");
        }
    }

    /// A `remote rename` in a terminal moves the push mark and leaves the
    /// checkout one behind.
    #[test]
    fn the_two_keys_may_name_different_remotes() {
        let read = parse_origin_marks(
            b"local\0remote.pushdefault\nhome\0local\0checkout.defaultremote\nfork\0",
        );
        assert_eq!(read.push_default.expect("a push mark").remote, "home");
        assert_eq!(read.checkout_default.as_deref(), Some("fork"));
        let checkout_only = parse_origin_marks(b"global\0checkout.defaultremote\norigin\0");
        assert!(checkout_only.push_default.is_none());
        assert_eq!(checkout_only.checkout_default.as_deref(), Some("origin"));
    }

    #[test]
    fn the_last_origin_record_per_key_is_the_effective_one() {
        let read = parse_origin_marks(
            b"global\0checkout.defaultremote\norigin\0global\0remote.pushdefault\norigin\0\
              local\0checkout.defaultremote\nfork\0local\0remote.pushdefault\nfork\0",
        );
        let pushes = read.push_default.expect("a push mark");
        assert_eq!(pushes.remote, "fork");
        assert!(pushes.local);
        assert_eq!(read.checkout_default.as_deref(), Some("fork"));
    }

    /// `remote add --end-of-options` can make a remote named `-x`.
    #[test]
    fn a_dashed_remote_name_survives_the_read() {
        let read = parse_origin_marks(b"local\0remote.pushdefault\n-x\0");
        assert_eq!(read.push_default.expect("a value").remote, "-x");
    }

    #[test]
    fn an_origin_mark_without_a_remote_names_nothing() {
        let empty =
            parse_origin_marks(b"local\0remote.pushdefault\n\0local\0checkout.defaultremote\n\0");
        assert_eq!(empty, OriginMarks::default());
        let bare =
            parse_origin_marks(b"local\0remote.pushdefault\0local\0checkout.defaultremote\0");
        assert_eq!(bare, OriginMarks::default());
        assert_eq!(parse_origin_marks(b""), OriginMarks::default());
    }

    /// Fixture recorded from git 2.55.
    #[test]
    fn the_marks_read_takes_both_keys_from_one_answer() {
        let marks = parse_push_marks(
            "main",
            b"global\0remote.pushdefault\nfork\0local\0branch.main.pushremote\norigin\0",
        );
        assert_eq!(marks.push_remote.as_deref(), Some("origin"));
        let marked = marks.push_default.expect("a mark");
        assert_eq!(marked.remote, "fork");
        assert!(!marked.local, "the global level set it");
    }

    #[test]
    fn the_last_record_per_key_is_the_effective_one() {
        let marks = parse_push_marks(
            "main",
            b"global\0remote.pushdefault\nfork\0local\0branch.main.pushremote\norigin\0\
              local\0remote.pushdefault\nhome\0",
        );
        let marked = marks.push_default.expect("a mark");
        assert_eq!(marked.remote, "home");
        assert!(marked.local);
    }

    #[test]
    fn an_empty_or_bare_key_names_nothing_and_still_overrides() {
        let empty = parse_push_marks(
            "main",
            b"global\0remote.pushdefault\nfork\0local\0remote.pushdefault\n\0",
        );
        assert!(empty.push_default.is_none());
        let bare = parse_push_marks(
            "main",
            b"global\0remote.pushdefault\nfork\0local\0remote.pushdefault\0",
        );
        assert!(bare.push_default.is_none());
        assert!(parse_push_marks("main", b"").push_remote.is_none());
    }

    /// git keeps the branch name's case in the key (2.55).
    #[test]
    fn a_branch_keeps_its_case_and_another_case_is_another_branch() {
        let bytes: &[u8] = b"local\0branch.Topic.pushremote\nfork\0";
        assert_eq!(
            parse_push_marks("Topic", bytes).push_remote.as_deref(),
            Some("fork")
        );
        assert!(parse_push_marks("topic", bytes).push_remote.is_none());
    }

    /// The escaping lives in the pattern; the parse compares as text.
    #[test]
    fn a_metacharacter_branch_name_is_matched_literally() {
        let bytes: &[u8] = b"local\0branch.wip.v2+x.pushremote\nfork\0";
        assert_eq!(
            parse_push_marks("wip.v2+x", bytes).push_remote.as_deref(),
            Some("fork")
        );
        assert!(parse_push_marks("wip", bytes).push_remote.is_none());
    }

    /// The separating newline is inside the record, so a value's own
    /// newlines cannot shift the scope/record pairing.
    #[test]
    fn a_value_holding_a_newline_does_not_shift_the_pairing() {
        let marks = parse_push_marks(
            "main",
            b"local\0remote.pushdefault\nfork\nx\0local\0branch.main.pushremote\norigin\0",
        );
        assert_eq!(marks.push_default.expect("a mark").remote, "fork\nx");
        assert_eq!(marks.push_remote.as_deref(), Some("origin"));
    }

    /// The tracking ref git names, by the tracked remote's own refspecs —
    /// whatever its shortening for the status would make of it.
    #[test]
    fn the_upstream_is_named_through_the_remotes_refspecs() {
        let fetch = |remote: &str, refspec: &str| (remote.to_string(), refspec.to_string());
        let refspecs = vec![
            fetch("origin", "+refs/heads/*:refs/remotes/origin/*"),
            fetch("origin", "+refs/pull/*/head:refs/remotes/origin/pr/*"),
            fetch("my/fork", "+refs/heads/*:refs/remotes/my/fork/*"),
            fetch("mirror", "+refs/heads/*:refs/remotes/copy/*"),
        ];
        let named = |tracks: &str, merge: &str| {
            let some = |value: &str| (!value.is_empty()).then(|| value.to_string());
            PushMarks {
                tracks: some(tracks),
                merge: some(merge),
                fetch: refspecs.clone(),
                ..PushMarks::default()
            }
            .upstream_name()
        };
        assert_eq!(
            named("origin", "refs/heads/base").as_deref(),
            Some("origin/base")
        );
        assert_eq!(
            named("my/fork", "refs/heads/feature/x").as_deref(),
            Some("my/fork/feature/x")
        );
        assert_eq!(
            named("origin", "refs/pull/12/head").as_deref(),
            Some("origin/pr/12"),
            "a pull request's head, under a refspec of its own"
        );
        assert_eq!(
            named("mirror", "refs/heads/main").as_deref(),
            Some("copy/main"),
            "fetched into another name than the remote's"
        );
        assert_eq!(
            named(".", "refs/heads/origin/base").as_deref(),
            Some("origin/base"),
            "a branch here, by its own name"
        );
        for (tracks, merge, why) in [
            ("origin", "trunk", "no refspec takes a bare name in"),
            ("gone", "refs/heads/base", "a remote with no refspecs"),
            (
                ".",
                "refs/remotes/x/y",
                "a branch here's merge that is no branch",
            ),
            ("origin", "", "half the keys"),
            ("", "refs/heads/base", "the other half"),
        ] {
            assert_eq!(named(tracks, merge), None, "{why}: git's own name stands");
        }
    }

    /// Fixture recorded from git 2.55: every fetch refspec in order, the
    /// first merge of several.
    #[test]
    fn the_multi_valued_keys_are_kept_as_git_keeps_them() {
        let marks = parse_push_marks(
            "main",
            b"local\0remote.origin.fetch\n+refs/heads/*:refs/remotes/origin/*\0\
              local\0remote.origin.fetch\n+refs/pull/*/head:refs/remotes/origin/pr/*\0\
              local\0remote.my.fork.fetch\n+refs/heads/*:refs/remotes/my/fork/*\0\
              local\0branch.main.remote\norigin\0\
              local\0branch.main.merge\nrefs/heads/main\0\
              local\0branch.main.merge\nrefs/heads/other\0",
        );
        assert_eq!(marks.merge.as_deref(), Some("refs/heads/main"));
        assert_eq!(
            marks.fetch,
            [
                (
                    "origin".to_string(),
                    "+refs/heads/*:refs/remotes/origin/*".to_string()
                ),
                (
                    "origin".to_string(),
                    "+refs/pull/*/head:refs/remotes/origin/pr/*".to_string()
                ),
                (
                    "my.fork".to_string(),
                    "+refs/heads/*:refs/remotes/my/fork/*".to_string()
                ),
            ]
        );
    }

    fn mark(branch: &str, remote: &str) -> BranchPushRemote {
        BranchPushRemote {
            branch: branch.to_string(),
            remote: remote.to_string(),
        }
    }

    /// Fixture recorded from git 2.55: the origin keys and the branches'
    /// own marks come in one answer, the branch name kept as written.
    #[test]
    fn every_branchs_own_mark_comes_with_the_origin_marks() {
        let bytes: &[u8] = b"local\0remote.pushdefault\nfork\0\
              local\0branch.wip.v2.pushremote\nmirror\0\
              local\0branch.Topic.pushremote\nfork\0";
        assert_eq!(
            parse_origin_marks(bytes)
                .push_default
                .expect("a mark")
                .remote,
            "fork"
        );
        assert_eq!(
            parse_branch_push_remotes(bytes),
            [mark("Topic", "fork"), mark("wip.v2", "mirror")],
            "in name order, dots inside the name kept"
        );
    }

    #[test]
    fn a_branchs_last_mark_wins_and_an_empty_one_unsets_it() {
        let bytes: &[u8] = b"global\0branch.main.pushremote\nfork\0\
              local\0branch.main.pushremote\norigin\0\
              global\0branch.topic.pushremote\nfork\0\
              local\0branch.topic.pushremote\n\0";
        assert_eq!(parse_branch_push_remotes(bytes), [mark("main", "origin")]);
        assert!(
            parse_branch_push_remotes(b"local\0branch.main.remote\norigin\0").is_empty(),
            "what a branch tracks is no mark"
        );
    }
}
