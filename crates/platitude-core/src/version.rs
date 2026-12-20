//! The installed git version against the supported minimum. Below it is a
//! fact reported, not an error: the app keeps working and says so
//! (internal-docs/gitの扱い.md).

use std::time::Duration;

use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::process::{GitCommand, GitExecutor};

/// Minimum supported git version; this definition alone owns the number
/// and its rationale: Ubuntu 24.04 LTS ships this git series.
/// Package evidence: <https://packages.ubuntu.com/noble/git>.
/// Support policy and the addition procedure: internal-docs/gitの扱い.md.
///
/// # Command compatibility audit
///
/// The forms below are available at this minimum. Evidence is the
/// versioned `git-scm.com/docs/git-<command>/<minimum>.0` manuals, gitcli(7)
/// for generic negated options and option terminators, and git.git's
/// matching `v<minimum>.0` Documentation sources when a manual redirects.
/// This is a compatibility record, not an argv template: builders own
/// the actual arguments, and real-git tests cover their combinations.
/// Git-LFS is a separately installed extension; `lfs version` probes it
/// and its availability is not guaranteed by this git minimum.
///
/// Shared arguments, environment and pathspecs:
/// - Executor: `-c color.ui=false`, `core.quotepath=false`,
///   `log.showSignature=false`, `i18n.logOutputEncoding=utf-8`,
///   `i18n.commitEncoding=utf-8` (both 1.5-era keys),
///   `diff.autoRefreshIndex=false`, `--no-optional-locks` (2.15);
///   `LC_ALL=C`, `GIT_EDITOR=true`, `GIT_TERMINAL_PROMPT=0` (2.3),
///   `GIT_OPTIONAL_LOCKS=0` (2.15); taken off every spawn, git's own
///   `local_repo_env` (environment.c, the same fifteen at the minimum and
///   2.55) with `GIT_EXTERNAL_DIFF`, `GIT_DIFF_OPTS`, the four pathspec
///   variables (environment.h), `GIT_NAMESPACE` and `GIT_REFLOG_ACTION`.
/// - Rebase: `GIT_SEQUENCE_EDITOR` (1.7.8), handed the rebase's own stdin
///   (`launch_specified_editor` sets nothing of it, and `start_command`
///   passes the parent's on — v2.43.0 `editor.c` / `run-command.c`;
///   `integrate_integration::todo` sends the plan that way on the minimum
///   binary); paths: `:(literal)` (1.9).
/// - A traced write's record (`process::trace`): `GIT_TRACE2_EVENT` set to
///   a receiver of the write's own (`process::trace_sink`) — a named pipe
///   on Windows, `af_unix:stream:<absolute path>` elsewhere, each process's
///   events on a connection of its own (trace2/tr2_dst.c) — and
///   `GIT_TRACE2_EVENT_BRIEF`;
///   `GIT_TRACE2_PARENT_SID` taken away (trace2/tr2_sid.c) — all at the
///   minimum's `v<minimum>.0` sources, the event fields read the same
///   (trace2/tr2_tgt_event.c), a write to a closed receiver failing with
///   `SIGPIPE` ignored. `integrate_integration::refused`, `push_refusals`
///   and `trace_record` read hooks off it over the socket on the minimum
///   binary.
/// - Diff shape: `-c diff.noprefix=false`, `diff.mnemonicPrefix=false`,
///   `diff.context=3`, `diff.submodule=short`, `diff.external=`, and
///   `diff.srcPrefix=a/` / `diff.dstPrefix=b/` (2.45; an unknown key is
///   ignored below it); mergetool: `-c mergetool.writeToTemp=true`.
/// - Temporary index / discard records: `-c core.hooksPath=<absent>`
///   (2.9), `core.splitIndex=false` (2.12), `core.fsmonitor=false`
///   (boolean form 2.36), `core.safecrlf=false`, `index.skipHash=true`
///   (2.40); `GIT_INDEX_FILE`, `GIT_AUTHOR_NAME`, `GIT_AUTHOR_EMAIL`,
///   `GIT_AUTHOR_DATE`, `GIT_COMMITTER_NAME`, `GIT_COMMITTER_EMAIL`,
///   `GIT_COMMITTER_DATE`. `discards_integration::recording` checks the
///   isolated index and hook behavior on the minimum binary.
///
/// Subcommands and their emitted options / formats:
/// - `--version`.
/// - `add`: `--all`, `--intent-to-add`, `--force`, `--sparse` (2.34).
/// - `apply`: `--cached`, `--reverse`, `--check`, `--whitespace=nowarn`,
///   `-` as the patch (standard input; `stage_integration` and
///   `discards_integration` run it on the minimum binary).
/// - `branch`: `-d`, `-D`, `-m`, `-M`, `--set-upstream-to=`,
///   `--end-of-options`.
/// - `cat-file`: `-s`, `blob`, `commit`, `--batch-check` (names on stdin, one
///   a line, each answered `<oid> <type> <size>` or `<name> missing` —
///   git-cat-file.txt v2.43.0; `opstate::detect_in`, and
///   `worktrees::load_in` by git-worktree(1) REFS' names for another
///   worktree's, where git is past the minimum: a reftable is 2.45+);
///   `check-attr`: `-z`, names, `--`,
///   `--source=<tree-ish>` (2.40; git-check-attr.txt v2.43.0);
///   `check-ignore`: `-z --stdin`, exit 1 when none is ignored
///   (`session::apply_forecast`).
/// - `check-mailmap`: `--end-of-options`, one or more `Name <address>` or
///   `<address>` contacts; prints each as `Name <address>` or `<address>`,
///   one a line, in the order given (v2.43.0 `builtin/check-mailmap.c` and
///   git-check-mailmap.txt "for each ... from the command-line",
///   parse-options' terminator; `identity::shown`).
/// - `checkout-index`: `--all`, over a temporary index (`GIT_INDEX_FILE`) —
///   another worktree's untracked files put in as `stash apply` puts a
///   stash's back; `carried_apply` runs it on the minimum binary.
/// - `cherry-pick` / `revert`: `--no-edit`, `--continue`, `--abort`,
///   `--skip`, `--quit`; `--no-edit` follows gitcli's negation rule.
/// - `clean`: `-f`, `-d`; `clone`: `[--] <repository> <directory>`.
/// - `commit`: `--amend`, `--allow-empty`, `--reset-author`, `--no-edit`,
///   `--cleanup=whitespace`, `--file` (`--file=-` reads standard input;
///   the `pre-commit` hook runs before it is read, and hooks get no stdin —
///   v2.43.0 `builtin/commit.c` / `hook.c`); a reword's amend under
///   `-c core.logAllRefUpdates=true` (git-config.txt v2.43.0: `true`
///   makes the missing reflog of a branch and of `HEAD`, and a reflog
///   that exists is written whatever the setting — `commit::amend_checked`,
///   `commit_integration` with reflogs off); `commit-tree`: `-p`, `-m`,
///   `-F -` (the message on stdin).
/// - `config`: `--get`, `--get-regexp`, `-z`, `--global`, `--local`,
///   `--show-scope` (2.26), `--unset`, `--unset-all`, `--fixed-value` (2.30)
///   with `--unset`, `--type=bool` (2.18), and
///   `<key> <value>` writes, `--add` among them. `checkout.defaultRemote` (2.19),
///   `remote.pushDefault`, and `filter.lfs.required` are supported keys, and
///   `merge.ff` (`only` among its values) and `branch.<name>.mergeOptions`
///   (git-config.txt / git-merge.txt v2.43.0; `identity::MergeFf`).
///   `lfs_integration` checks typed bool reads; absent `--unset` exits 5.
/// - `diff`: `--cached`, `--no-ext-diff`, `--no-textconv`, `--find-renames`,
///   `--no-renames`, `--name-status`, `--diff-filter=`, `-z`, `--no-index`
///   (1.5.1), `--end-of-options` (2.24).
/// - `diff-tree`: `-r`, `--no-commit-id`, `-z`, `--name-status`,
///   `--name-only`, `--diff-filter=`, `--find-renames`, `--no-renames`,
///   `--root`, `--no-ext-diff`, `-p`, `--binary`, `--full-index`,
///   `--no-color`, `--end-of-options`, `--quiet` (diff-options; exit 1
///   where the commit changes something).
/// - `diff-index`: `--cached --quiet <tree-ish> --` (exit 1 where the index
///   differs). `commit_integration` holds both answers for an amend.
///   Without `--cached`, `--name-only -z --no-renames --diff-filter=`
///   `--end-of-options <tree-ish> --`: the working tree by the index's stat
///   data, a file not up to date listed unread (git-diff-index.txt
///   v2.43.0); `lfs_integration` runs it and `check-attr --source` on the
///   minimum binary (`lfs::smudged_by_reset`).
/// - `hash-object`: `--stdin-paths` (paths a line each: one opening with
///   `"` is C-unquoted, a trailing carriage return dropped —
///   `session::stash_landing`).
/// - `fetch`: `--prune`, `--all`; `pull`: `--ff-only`, `--no-rebase`,
///   `--no-autostash` (2.9) (the first two long before the minimum;
///   `--ff-only` wins over `pull.rebase` since 2.33, and `--no-rebase`
///   keeps the rebase path's clean-tree check out of a fast-forward).
/// - `for-each-ref`: `--points-at=` (2.7), `--count`,
///   `--sort=refname:short`, `--format=` with `refname[:short|:lstrip=2]`,
///   `objecttype`, `objectname`, `*objectname`, `upstream[:track]`,
///   `upstream:remotename`, `upstream:remoteref` (both 2.16), `HEAD`,
///   `creatordate:unix`, `push`, `push:remotename`, `push:remoteref`,
///   `push:track`. What the two upstream fields carry is read whole through
///   a row's push: `.` by `push_default_integration` /
///   `upstream_here_integration`, a merge outside `refs/heads/` by
///   `push_default_integration`.
///   `-c push.default=current` plus `refs/heads/<branch>` is covered by
///   `push_default_integration`, including the push destination fields.
/// - `log`: `-z`, `-1`, `-r`, `-p`, `--name-status`, `--date-order`,
///   `--branches`, `--remotes`,
///   `--tags`, `--max-count=`, `--ignore-missing`, `--reverse`,
///   `--exclude=` (applies to the next `--branches` / `--remotes` /
///   `--tags` by the short name there, and is spent by it —
///   rev-list-options.txt, included by git-log.txt in v2.43.0; its `*`
///   crossing `/` is pinned by `session_integration::hidden`),
///   `--format=`, `--end-of-options`, `--walk-reflogs`, `--date=unix`
///   (2.9), `--shortstat`, `--diff-merges=first-parent` (2.31),
///   `--no-walk[=unsorted]`, `--no-ext-diff`, `--find-renames`,
///   `--since=` (a number of nine digits or more is seconds since the
///   epoch — v2.43.0 `date.c` `match_digit`).
///   `-z` is in diff-options.txt's git-log section. Under
///   `--walk-reflogs`, `--since` and `--max-count` go by the reflogs'
///   lines: each step takes the reflog whose next line is the newest by
///   its own time (v2.43.0 `reflog-walk.c` `next_reflog_entry`), so the
///   lines of the reflogs named come out as one run, newest first where
///   each reflog's own lines are in order; `--since` keeps the ones at
///   or after it by that time, every line still walked (`revision.c`
///   `comparison_date`, `get_revision_1`), and `--max-count` stops at
///   that many of them (`discards_integration::reading`). Reflogs named
///   `HEAD`, `main-worktree/HEAD`, `worktrees/<id>/HEAD`, and
///   `refs/pgg/discards` follow git-worktree(1) REFS;
///   `discards_integration` checks the cross-worktree reads.
/// - `ls-files`: `-z`, `--eol` (2.8), `--unmerged`, `--others`,
///   `--exclude-standard`, `--stage`, pathspecs.
/// - `ls-remote`: `--tags`, `--heads`, `--end-of-options`, `--`,
///   multiple patterns. A peeled `refs/tags/<t>^{}` line requires its
///   own explicit pattern; the base tag pattern alone does not match it.
/// - `ls-tree`: `-r`, `-z`, `--name-only`, `--full-tree`,
///   `--end-of-options`.
/// - `merge`: `--no-edit`, `--no-ff`, `--ff-only`, `--squash`,
///   `--no-autostash` (2.27), `--continue`, `--abort`, `--quit`, `-m`,
///   `--no-log`; `merge-base`: `--is-ancestor`. `fmt-merge-msg` on stdin,
///   one line in the form `git merge` hands it (`<id>\t\tbranch 'x' of .`):
///   less its credit lines, the message `git merge x` writes, word for word
///   on the minimum binary
///   (`pressed_row::a_moved_branch_merged_by_its_commit_is_titled_as_git_titles_the_branch`).
/// - `merge-tree`: `--write-tree`, `--no-messages`, `-z` (2.38) and
///   `--merge-base=<commit>` (2.40), on two commits — trees only from 2.45.
///   Exit 1 is a merge with conflicts (`session::apply_forecast`).
/// - `mergetool`: `--no-prompt`, `--gui`, `--tool=`, `--tool-help`;
///   custom recipes are read with `config --get-regexp`.
/// - `mktree` on an empty stdin: writes and names the empty tree (outside
///   `--batch`, v2.43.0 `builtin/mktree.c`; the Documentation names stdin
///   and the printed id only). `discards_integration::recording` notes on
///   it on the minimum binary.
/// - `name-rev`: `--name-only`, `--refs=refs/heads/*`.
/// - `push`: `--porcelain`, `--set-upstream`, `--force-with-lease[=ref:oid]`,
///   `--force`, `--delete`, `--no-follow-tags` (`OPT_BIT` in v2.43.0
///   `builtin/push.c`; gitcli's negation over `push.followTags`). `remote_`
///   integration tests check lease plus deletion of qualified branch/tag
///   refs: matching object deletes; stale or absent object rejects with
///   stale info and exit 1; a followTags user's push sends the branch alone.
/// - `read-tree <tree-ish>` uses a temporary index; `write-tree` one too,
///   or the worktree's own for the tree it holds (`session::stash_landing`).
/// - `rebase`: `--interactive`, `--no-rebase-merges`, `--onto`, `--root`,
///   `--continue`, `--abort`, `--skip`, `--quit`,
///   `--no-autostash` (`OPT_AUTOSTASH` in v2.43.0 `builtin/rebase.c`).
/// - `remote`: `add`, `set-url`, `remove`, `--end-of-options`,
///   `get-url --push --`. `remove` takes the local `remote.pushDefault` and
///   `branch.*.pushRemote` naming the remote with it and leaves
///   `checkout.defaultRemote`; a remote only the global file defines is
///   refused (`remote_remove_integration`, on the minimum binary).
/// - `reset`: `--quiet`, `--soft`, `--mixed`, `--hard`; see the
///   unsupported forms at the end of this file for option termination.
/// - `restore`: `--ours`, `--theirs`, `--staged`, `--worktree` (combined).
/// - `rev-list`: `--count`, `--merges`, `--not`, `--remotes`,
///   `--max-count=`, `--branches`, `--exclude=`, `--glob=`,
///   `--ignore-missing`, `--parents`, `--tags`, `--no-walk`,
///   `--date-order`, `--first-parent`, `^<commit>^@` (all its parents
///   left out — gitrevisions(7), unchanged from 2.42 to 2.55;
///   `commit::reworded`); `--stdin` (`log`'s too — rev-list-options.txt
///   v2.43.0, outside the `git-rev-list` block): commits one a line,
///   `^<commit>` for what to leave out, a `--not` on the command line
///   binding no line of it and no id there weighed against the ref names;
///   and, a line each from 2.42 on, the options that name revisions —
///   `--branches`, `--remotes`, `--tags`, `--exclude=`, `--glob=`, `--not`
///   (v2.43.0 `revision.c` `read_revisions_from_stdin`;
///   `session::hidden::WalkStarts`, `session::undrawn`).
/// - `rev-parse`: `--verify`, `-q` / `--quiet`, `--git-path`,
///   `--path-format=absolute` (2.31), `--show-toplevel`,
///   `--absolute-git-dir`, `--show-object-format`, `--show-ref-format`
///   (2.45; written back as given by the git before, which has no
///   reftable — `repo::open`, `opstate::detect`), `--resolve-git-dir
///   <path>` (under `GIT_CONFIG_NOSYSTEM=1` and
///   `GIT_CONFIG_GLOBAL=/dev/null`, 2.32),
///   `--symbolic-full-name`,
///   `--show-prefix`, `--is-bare-repository`, `--end-of-options`,
///   `<rev>^{commit}`, `<rev>^{tree}`, `<ref>@{<n>}` (the n-th prior
///   value off the ref's reflog — gitrevisions(7); one past the oldest
///   line, the value that line replaced, measured on 2.55 —
///   `commit::amend_checked`).
/// - `rm`: `--cached`, `-r`, `-f` / `--force`, `--quiet`, `--ignore-unmatch`.
/// - `show`: `-z`, `-r`, `--name-status`, `--find-renames`,
///   `--diff-merges=first-parent` (2.31), `--format=`.
/// - `stash`: `list -z --format=` (`--date=unix` as `log`'s, which `%gd`
///   then spells `stash@{<reflog seconds>}`), `push -m` / `--message`,
///   `--include-untracked`, `--keep-index`, `--staged` (2.35),
///   `apply --index` / `--no-index` (gitcli's negation of the `OPT_BOOL`,
///   against `stash.index` (2.52)) of a commit (git-stash.txt v2.43.0:
///   "`<stash>` may be any commit that looks like" one, for apply only),
///   `drop stash@{<date>}` (the reflog date form, git-stash.txt's
///   `stash@{2.hours.ago}`; which entry it removes is v2.43.0 `reflog.c`
///   `reflog_delete`, `stash::place`), `store -m`.
/// - `status`: `--porcelain=v2` (2.11), `-z`, `--branch`, `-uall`, `-uno`.
/// - `switch`: `--create`, `--force-create`, `--track`, `--no-track`.
///   `upstream_integration` checks `--no-track` plus `--force-create`;
///   the manual does not explicitly describe this combination.
/// - `symbolic-ref`: `-q`; `tag`: `--delete`,
///   `--end-of-options`.
/// - `update-index`: `-z --stdin` (with `--force-remove`: every stage of
///   each path off; with `--add`: the untracked files a stash takes in, a
///   folder holding a repository passed over as `--include-untracked` passes
///   it — `stash::push`), `-z --index-info` (`ls-files --stage -z`'s lines,
///   `discards::entry_apart`, and `ls-tree -z`'s, `discards::copy`);
///   `update-ref`: `--create-reflog` (2.6), `-m`,
///   `<ref> <new>`, `--end-of-options <ref> <new> ""` (create-only CAS),
///   `-m <msg> --end-of-options <ref> <new> <old>` (CAS; `branch::move_if_at`),
///   `-m <msg> [--no-deref] <ref> <new> <old>` (CAS; `--no-deref` writes a
///   detached `HEAD` itself — git-update-ref.txt v2.43.0;
///   `commit::amend_checked`).
/// - `var`: `GIT_AUTHOR_IDENT`, `GIT_COMMITTER_IDENT`, one a call — read
///   strict (v2.43.0 `builtin/var.c` `cmd_var`:
///   `git_var->read(IDENT_STRICT)`), dying with exit 128 where `git
///   commit` would (`identity::read::person`).
/// - `worktree`: `list --porcelain -z` (`-z` 2.36), `remove -- <path>`
///   and `move -- <worktree> <new-path>` (both 2.17), `add --quiet
///   [-b <name>] [--track] [--detach] -- <path> <start>` (`OPT__QUIET` in
///   v2.43.0, passed on to the checkout's `reset`).
///   `worktree_add` tests the branch-before-directory check and the
///   option-like branch name trap; the app rejects both before writing.
///   `worktree_move` tests git's refusals (a lock, the main worktree,
///   checked-out submodules, a folder that is gone, a path another
///   worktree still lists); git moves into a directory already at
///   `<new-path>` (v2.43.0 `builtin/worktree.c`), which the app turns down
///   before writing.
///
/// Pretty formats: `%H %h %P %T %an %ae %aN %aE %at %aI %cn %ce %cN %cE %ct %cI %B %s`
/// `%gd %gD %gs %G? %GS %GK %xNN`; `%(trailers:...)` with `key=`,
/// `valueonly`, `only`, `unfold`, `separator=`. These are documented in
/// pretty-formats; `creatordate:unix` delegates to log's unix date format.
pub const MINIMUM_GIT: (u32, u32) = (2, 43);

/// [`MINIMUM_GIT`] formatted for the UI and error messages.
pub fn minimum_string() -> String {
    format!("{}.{}", MINIMUM_GIT.0, MINIMUM_GIT.1)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    /// The full version string as printed by git (for display).
    pub raw: String,
}

impl GitVersion {
    /// Parses lines like `git version 2.51.0.windows.1` or
    /// `git version 2.39.2 (Apple Git-143)`.
    pub fn parse(line: &str) -> Option<Self> {
        let rest = line.trim().strip_prefix("git version ")?;
        let mut parts = rest.split(['.', ' ']);
        let major = leading_number(parts.next()?)?;
        let minor = leading_number(parts.next()?)?;
        let patch = parts.next().and_then(leading_number).unwrap_or(0);
        Some(Self {
            major,
            minor,
            patch,
            raw: rest.trim().to_string(),
        })
    }

    pub fn supported(&self) -> bool {
        (self.major, self.minor) >= MINIMUM_GIT
    }
}

fn leading_number(part: &str) -> Option<u32> {
    let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// What one candidate git answered when asked its version. An old git
/// still runs the app, and `Missing` vs `Failed` is what a reader needs to
/// fix a typed path. The wording is the caller's; this carries only what
/// git or the OS said. Facts, not a verdict: an API that answered `Err`
/// for an old git would claim to stop what nothing stops, and be misread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Probe {
    /// It ran, and named a version at or above [`MINIMUM_GIT`].
    Supported(GitVersion),
    /// It ran, and named an older one.
    Old(GitVersion),
    /// There is nothing to run at that path.
    Missing,
    /// It could not be started, or it started and did not answer like
    /// git. `message` is the reason in git's or the OS's own words.
    Failed { message: String },
}

impl Probe {
    /// Whether git answered at all — the two versions, old or not.
    pub fn answered(&self) -> bool {
        matches!(self, Self::Supported(_) | Self::Old(_))
    }

    /// The version string git printed, or empty where it printed none.
    pub fn version(&self) -> &str {
        match self {
            Self::Supported(v) | Self::Old(v) => &v.raw,
            _ => "",
        }
    }
}

/// Asks one git binary for its version, on an executor of its own,
/// leaving the running one alone. `program` names the binary: where
/// [`crate::settings::Defaults::git_path`] is empty, the caller passes the
/// `PATH`'s git it settled ([`crate::process::path_git`]), not the empty
/// value.
pub async fn probe(program: impl Into<std::ffi::OsString>, cancel: &CancellationToken) -> Probe {
    let executor = GitExecutor::new(program);
    match detect(&executor, cancel).await {
        Ok(version) if version.supported() => Probe::Supported(version),
        Ok(version) => Probe::Old(version),
        Err(GitError::GitNotFound { .. }) => Probe::Missing,
        Err(error) => Probe::Failed {
            message: error.to_string(),
        },
    }
}

pub async fn detect(
    executor: &GitExecutor,
    cancel: &CancellationToken,
) -> Result<GitVersion, GitError> {
    let cmd = GitCommand::new()
        .arg("--version")
        .timeout(Duration::from_secs(10));
    let out = executor.run(cmd, cancel).await?;
    let text = out.stdout_utf8();
    GitVersion::parse(&text).ok_or_else(|| GitError::UnexpectedOutput {
        command: "git --version".to_string(),
        message: text.trim().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_version() {
        let v = GitVersion::parse("git version 2.40.0").unwrap();
        assert_eq!((v.major, v.minor, v.patch), (2, 40, 0));
        assert_eq!(v.raw, "2.40.0");
    }

    #[test]
    fn parses_windows_version() {
        let v = GitVersion::parse("git version 2.51.0.windows.1\n").unwrap();
        assert_eq!((v.major, v.minor, v.patch), (2, 51, 0));
    }

    #[test]
    fn parses_apple_suffix() {
        let v = GitVersion::parse("git version 2.39.2 (Apple Git-143)").unwrap();
        assert_eq!((v.major, v.minor, v.patch), (2, 39, 2));
    }

    #[test]
    fn parses_rc_version() {
        let v = GitVersion::parse("git version 2.44.0-rc1").unwrap();
        assert_eq!((v.major, v.minor, v.patch), (2, 44, 0));
    }

    #[test]
    fn rejects_garbage() {
        assert!(GitVersion::parse("not git").is_none());
        assert!(GitVersion::parse("git version x.y").is_none());
    }

    #[test]
    fn support_boundaries() {
        let mk = |maj, min| GitVersion {
            major: maj,
            minor: min,
            patch: 0,
            raw: String::new(),
        };
        let (major, minor) = MINIMUM_GIT;
        let (below_major, below_minor) = if minor > 0 {
            (major, minor - 1)
        } else {
            (major - 1, u32::MAX)
        };
        assert!(!mk(below_major, below_minor).supported());
        assert!(mk(major, minor).supported());
        assert!(mk(major, minor + 1).supported());
        assert!(mk(major + 1, 0).supported());
    }
}

// Unsupported forms at MINIMUM_GIT (newer development git can hide these):
// - `reset --end-of-options` is rejected despite gitcli's general rule.
//   Resolve names with `rev-parse --end-of-options`, then pass object ids.
//   `branch`, `switch`, `tag`, `remote add/set-url/remove`, `ls-remote`,
//   `rev-parse --verify --quiet`, `log -1 --format=`, and `stash list`
//   accept the terminator on the minimum binary.
// - `cherry-pick --empty=...` requires 2.45; skip an empty stop instead.
// - `config get/set/unset/list` subcommands require 2.46; use old forms.
// - `for-each-ref %(is-base:...)` requires 2.47.
// - `rev-list -z` requires 2.49; `log -z` is available at the minimum.
// - The bundled `vscode` mergetool recipe requires 2.47; an explicit
//   `mergetool.vscode.cmd` works without it. `smerge` exists since 2.22.
//   Recipes only launch external tools; they do not install the tools.
// `%(ahead-behind:...)` exists since 2.41 and is allowed but not emitted.
