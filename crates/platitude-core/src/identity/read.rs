//! What git will attribute a commit to, and whether it will sign it —
//! read out of the configuration in one call.

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Identity {
    pub name: Option<String>,
    pub email: Option<String>,
}

impl Identity {
    /// True when git has everything it needs to commit without guessing.
    pub fn is_complete(&self) -> bool {
        self.name.is_some() && self.email.is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignatureFormat {
    /// `gpg.format` unset or `openpgp` — gpg-agent handles the key.
    OpenPgp,
    /// `ssh` — ssh-agent, or an unencrypted key file.
    Ssh,
    /// `x509` — gpgsm.
    X509,
}

impl SignatureFormat {
    fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "ssh" => SignatureFormat::Ssh,
            "x509" => SignatureFormat::X509,
            _ => SignatureFormat::OpenPgp,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            SignatureFormat::OpenPgp => "openpgp",
            SignatureFormat::Ssh => "ssh",
            SignatureFormat::X509 => "x509",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SigningConfig {
    /// `commit.gpgsign`: every commit is signed.
    pub sign_commits: bool,
    /// `tag.gpgsign`: every annotated tag is signed.
    pub sign_tags: bool,
    pub format: SignatureFormat,
    /// `user.signingkey`; `None` means git picks by the committer identity.
    pub key: Option<String>,
}

impl Default for SigningConfig {
    fn default() -> Self {
        Self {
            sign_commits: false,
            sign_tags: false,
            format: SignatureFormat::OpenPgp,
            key: None,
        }
    }
}

impl SigningConfig {
    pub fn is_active(&self) -> bool {
        self.sign_commits || self.sign_tags
    }
}

/// Identity and signing configuration, read in one `git config` call, and
/// the two people git records a commit with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuthorConfig {
    /// `user.name` / `user.email` as configured — what the identity boxes
    /// hold and write. Who a commit is by is [`Self::recorded`]'s.
    pub identity: Identity,
    pub signing: SigningConfig,
    /// The author and the committer git records a commit with now
    /// ([`recorded`]).
    pub recorded: Recorded,
    /// Whether a merge that could fast-forward makes a merge commit, which
    /// takes the identity (`menu` `Row::Merge`). Read here, in the same
    /// `git config` call, so knowing it costs no process.
    pub merge_ff: MergeFf,
}

/// The two people git records a commit with, as `git var` spells them — the
/// name and the address a commit carries, not only off `user.*`: `author.*`
/// / `committer.*`, the `GIT_AUTHOR_*` / `GIT_COMMITTER_*` and `EMAIL`
/// variables and a name and address git works out of the machine stand
/// before it, an empty `user.email` is `<>` (an address of `None`), and a
/// name is trimmed of what git drops from its ends. `None` where git
/// refuses that one by its strict check ([`recorded`]); both `None` until
/// read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recorded {
    pub author: Option<Identity>,
    pub committer: Option<Identity>,
}

impl Recorded {
    /// Which of the two git can record.
    pub fn recordable(&self) -> Recordable {
        Recordable {
            author: self.author.is_some(),
            committer: self.committer.is_some(),
        }
    }
}

/// Which of a commit's two people git has a name and an address for, by
/// its own strict check ([`Recorded::recordable`]). A reader with no answer
/// yet goes by [`Self::UNKNOWN`]: nothing is held back that git may take.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Recordable {
    /// `git var GIT_AUTHOR_IDENT` answers.
    pub author: bool,
    /// `git var GIT_COMMITTER_IDENT` answers.
    pub committer: bool,
}

impl Recordable {
    /// Nothing known: both taken as there, so git answers at the press.
    pub const UNKNOWN: Self = Self {
        author: true,
        committer: true,
    };

    /// Whether git can record what a press `needs`.
    pub fn meets(self, needs: Needs) -> bool {
        match needs {
            Needs::Committer => self.committer,
            Needs::Both => self.author && self.committer,
        }
    }
}

/// Which of a commit's two people a press has git record. Every commit git
/// writes names its committer; its author is the identity's own only where
/// nothing hands it another. Measured on 2.55 with `user.useConfigOnly` and
/// only `author.*` or only `committer.*` set:
///
/// - the committer alone: `commit --amend` without `--reset-author` (the
///   details pane's Save too), `cherry-pick` and the `commit` or
///   `--continue` that ends a stopped one (`CHERRY_PICK_HEAD` hands its
///   author), `rebase` and `rebase -i` with `squash`, `fixup`, `drop` or an
///   `exec git commit --amend` (the plan's reword), `rebase --continue`,
///   all short of `--root`;
/// - both: `commit`, `commit --amend --reset-author`, `revert` and the
///   `commit` that ends a stopped one, a `merge` that makes a merge commit
///   and the `commit` that ends a stopped one, a `commit` inside a stopped
///   rebase (it reads none of the rebase's author), and any `rebase --root`,
///   which lays an empty root commit of the identity's own first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    Committer,
    Both,
}

impl Needs {
    /// What the commit box's `git commit` takes: an amend keeps HEAD's
    /// author unless it takes it over (`reset_author`), and a cherry-pick
    /// standing here (`picking`) hands the commit that ends it the picked
    /// commit's; anything else is a commit of the identity's own.
    pub fn of_commit(amend: bool, reset_author: bool, picking: bool) -> Self {
        if (amend && !reset_author) || (!amend && picking) {
            Needs::Committer
        } else {
            Needs::Both
        }
    }

    /// What the `--continue` of `op` takes where it makes the stopped step's
    /// commit — the resolution staged: a rebase's keeps the stopped commit's
    /// author (its `author-script`), a cherry-pick's the picked one's
    /// (`CHERRY_PICK_HEAD`), and every step after either keeps its own; a
    /// revert's commits are one's own. A merge's is the commit box's
    /// ([`Self::of_commit`]). Measured on 2.55 (`identity_integration`).
    pub fn of_continue(op: crate::integrate::InProgress) -> Self {
        use crate::integrate::InProgress;
        match op {
            InProgress::Rebase | InProgress::CherryPick => Needs::Committer,
            InProgress::Revert | InProgress::Merge => Needs::Both,
        }
    }

    /// The word QML reads it by.
    pub fn word(self) -> &'static str {
        match self {
            Needs::Committer => "committer",
            Needs::Both => "both",
        }
    }
}

/// What `git merge` does where it could fast-forward, as `merge.ff` and
/// `branch.<name>.mergeOptions` set it (v2.43.0 `builtin/merge.c`
/// `git_merge_config`, `parse_branch_merge_options`): the options of the
/// branch HEAD is on are read after `merge.ff` and win where they name one
/// of `--ff` / `--no-ff` / `--ff-only`; the last record of each key
/// stands, a value git does not know leaving the one before it. Measured on
/// 2.55: `merge.ff=false` and `mergeOptions = --no-ff` each make a merge
/// commit, which takes the identity, and `mergeOptions = --ff` over
/// `merge.ff=false` fast-forwards. The options are split at blanks with the
/// quotes taken off — git's own split (`split_cmdline`) keeps a quoted blank
/// inside one word, which no fast-forward option holds — and an abbreviated
/// option (`--no-f`) is not read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MergeFf {
    /// `merge.ff`; `None` unset.
    config: Option<FfMode>,
    /// Each branch's `mergeOptions` as its last record left it: the last
    /// fast-forward option it names, `None` for none.
    branches: Vec<(String, Option<FfMode>)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FfMode {
    Allow,
    Never,
    Only,
}

impl MergeFf {
    /// Whether a merge into `branch` — empty while HEAD is detached, where
    /// git reads no branch's options — makes a merge commit where it could
    /// fast-forward.
    pub fn never_onto(&self, branch: &str) -> bool {
        let options = (!branch.is_empty())
            .then(|| self.branches.iter().find(|(name, _)| name == branch))
            .flatten()
            .and_then(|(_, mode)| *mode);
        options.or(self.config) == Some(FfMode::Never)
    }

    fn read_config(&mut self, value: Option<&str>) {
        let mode = match value {
            Some(value) if value.trim() == "only" => Some(FfMode::Only),
            value => config::parse_maybe_bool(value)
                .map(|ff| if ff { FfMode::Allow } else { FfMode::Never }),
        };
        if mode.is_some() {
            self.config = mode;
        }
    }

    fn read_options(&mut self, branch: &str, value: &str) {
        let mode = value
            .split_whitespace()
            .map(|word| word.trim_matches(|c| c == '"' || c == '\''))
            .filter_map(|word| match word {
                "--ff" => Some(FfMode::Allow),
                "--no-ff" => Some(FfMode::Never),
                "--ff-only" => Some(FfMode::Only),
                _ => None,
            })
            .next_back();
        match self.branches.iter_mut().find(|(name, _)| name == branch) {
            Some((_, held)) => *held = mode,
            None => self.branches.push((branch.to_string(), mode)),
        }
    }
}

/// Keys read together; `--get-regexp` normalizes the section and the key
/// to lower case, so `tag.gpgSign` arrives as `tag.gpgsign` — a branch's
/// name between them keeps its case.
const CONFIG_PATTERN: &str = r"^(user\.(name|email|signingkey)|commit\.gpgsign|tag\.gpgsign|gpg\.format|merge\.ff|branch\..+\.mergeoptions)$";

pub async fn load(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<AuthorConfig, GitError> {
    let mut config = configured(executor, workdir, cancel).await?;
    config.recorded = recorded(executor, workdir, cancel).await?;
    Ok(config)
}

/// [`load`]'s configuration alone, [`AuthorConfig::recorded`] left
/// unanswered (both `None`): what a write reads itself back by.
pub(super) async fn configured(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<AuthorConfig, GitError> {
    let out = config::get_regexp(executor, workdir, CONFIG_PATTERN, cancel).await?;
    Ok(parse_config(&out))
}

/// The author and the committer git records a commit with:
/// `git var GIT_AUTHOR_IDENT` and `GIT_COMMITTER_IDENT`, which print each
/// as a commit records it (`Name <address> <date>`) and answer with the
/// strict check `git commit` makes — exit 128 (`Author identity
/// unknown` / `Committer identity unknown`, a name of nothing but the
/// characters git drops) exactly where the commit would fail (measured on
/// 2.55: `identity_integration`), a name or address it works out of the
/// machine and cannot vouch for (`user@host.(none)`) among them. Asked
/// through the executor the writes go through, so it sees the environment
/// the commit will — and in the folder the press runs in, so a repository's
/// own file, `config.worktree` and `includeIf` count as they will.
///
/// A limit no read ahead can see: an `includeIf "onbranch:"` identity is
/// git's only while HEAD is on that branch. A press that starts a second
/// git while HEAD is detached — the final `commit --amend` of a squash, the
/// plan's reword (`exec git commit --amend`) — reads the configuration
/// without it, and fails there where this read, made on the branch, said
/// yes. A stop is no such press: the status behind it shows HEAD detached,
/// the identity is read again there (`RepoSession::authorship_status`), and
/// the `--continue` it waits for is asked against that read
/// ([`Needs::of_continue`]).
async fn recorded(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Recorded, GitError> {
    Ok(Recorded {
        author: person(executor, workdir, "GIT_AUTHOR_IDENT", cancel).await?,
        committer: person(executor, workdir, "GIT_COMMITTER_IDENT", cancel).await?,
    })
}

/// One of [`recorded`]'s two questions. Only exit 128 over git's own words
/// is "none": git dying over a configuration file it could not open — on
/// Windows, one another git was replacing, on the second run the executor
/// asks too (`process::config_unread`) — says nothing of the identity, and
/// fails the read instead.
async fn person(
    executor: &GitExecutor,
    workdir: &Path,
    ident: &str,
    cancel: &CancellationToken,
) -> Result<Option<Identity>, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .answers_by_code(128)
        .args(["var", ident]);
    let out = executor.run_unchecked(cmd, cancel).await?;
    match out.code {
        0 => super::shown::parse_contact(&out.stdout_utf8())
            .map(Some)
            .ok_or_else(|| GitError::UnexpectedOutput {
                command: format!("git var {ident}"),
                message: "the person is not `Name <address> <date>`".to_string(),
            }),
        128 if !crate::process::config_unread::died_over_a_file(&out.stderr_utf8()) => Ok(None),
        _ => Err(out.failed()),
    }
}

pub(super) fn parse_config(bytes: &[u8]) -> AuthorConfig {
    let mut parsed = AuthorConfig::default();
    for record in config::parse_z_records(bytes) {
        let value = record.value().unwrap_or_default().trim();
        match record.key().trim() {
            "user.name" => parsed.identity.name = non_empty(value),
            "user.email" => parsed.identity.email = non_empty(value),
            "user.signingkey" => parsed.signing.key = non_empty(value),
            "commit.gpgsign" => parsed.signing.sign_commits = config::parse_bool(record.value()),
            "tag.gpgsign" => parsed.signing.sign_tags = config::parse_bool(record.value()),
            "gpg.format" => parsed.signing.format = SignatureFormat::parse(value),
            "merge.ff" => parsed.merge_ff.read_config(record.value()),
            key => {
                if let Some(branch) = key
                    .strip_prefix("branch.")
                    .and_then(|rest| rest.strip_suffix(".mergeoptions"))
                {
                    parsed.merge_ff.read_options(branch, value);
                }
            }
        }
    }
    parsed
}

fn non_empty(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::z;

    #[test]
    fn parses_identity_and_signing() {
        let bytes = z(&[
            "user.name\nAda Lovelace",
            "user.email\nada@example.com",
            "user.signingkey\nABCD1234",
            "commit.gpgsign\ntrue",
            "gpg.format\nssh",
        ]);
        let config = parse_config(&bytes);
        assert_eq!(config.identity.name.as_deref(), Some("Ada Lovelace"));
        assert_eq!(config.identity.email.as_deref(), Some("ada@example.com"));
        assert!(config.identity.is_complete());
        assert!(config.signing.sign_commits);
        assert!(!config.signing.sign_tags);
        assert_eq!(config.signing.format, SignatureFormat::Ssh);
        assert_eq!(config.signing.key.as_deref(), Some("ABCD1234"));
        assert!(config.signing.is_active());
    }

    #[test]
    fn an_empty_configuration_is_incomplete_and_unsigned() {
        let config = parse_config(b"");
        assert!(!config.identity.is_complete());
        assert!(!config.signing.is_active());
        assert_eq!(config.signing.format, SignatureFormat::OpenPgp);
    }

    #[test]
    fn a_half_set_identity_is_incomplete() {
        let config = parse_config(&z(&["user.name\nAda"]));
        assert!(!config.identity.is_complete());
    }

    #[test]
    fn a_valueless_key_means_true_and_an_empty_value_means_false() {
        let config = parse_config(&z(&["commit.gpgsign"]));
        assert!(config.signing.sign_commits);
        let config = parse_config(&z(&["commit.gpgsign\n"]));
        assert!(!config.signing.sign_commits);
    }

    /// `merge.ff` false, or the branch's options ending on `--no-ff`, make
    /// a merge commit where git could fast-forward; the branch's options
    /// win over `merge.ff`, the last record of each key stands, and a word
    /// git does not know leaves the value before it. Detached, no branch's
    /// options are read.
    #[test]
    fn a_merge_makes_a_commit_as_merge_ff_and_the_branchs_options_say() {
        let never =
            |records: &[&str], branch: &str| parse_config(&z(records)).merge_ff.never_onto(branch);
        assert!(!never(&[], "main"), "nothing set fast-forwards");
        assert!(never(&["merge.ff\nfalse"], "main"));
        assert!(never(&["merge.ff\nfalse"], ""), "detached too");
        assert!(!never(&["merge.ff\nonly"], "main"));
        assert!(!never(&["merge.ff\nfalse", "merge.ff\ntrue"], "main"));
        assert!(never(&["merge.ff\nfalse", "merge.ff\nsometimes"], "main"));
        assert!(!never(&["merge.ff"], "main"), "a valueless key is true");
        assert!(never(&["merge.ff\n"], "main"), "an empty value is false");
        assert!(never(&["branch.main.mergeoptions\n--no-ff"], "main"));
        assert!(!never(&["branch.main.mergeoptions\n--no-ff"], "other"));
        assert!(!never(&["branch.main.mergeoptions\n--no-ff"], ""));
        assert!(never(
            &["branch.Topic.mergeoptions\n--log \"--no-ff\""],
            "Topic"
        ));
        assert!(
            !never(&["branch.Topic.mergeoptions\n--no-ff"], "topic"),
            "a branch's name keeps its case"
        );
        assert!(!never(
            &["merge.ff\nfalse", "branch.main.mergeoptions\n--ff"],
            "main"
        ));
        assert!(
            never(
                &["merge.ff\nfalse", "branch.main.mergeoptions\n--log"],
                "main"
            ),
            "options naming none leave merge.ff's"
        );
        assert!(!never(&["branch.main.mergeoptions\n--no-ff --ff"], "main"));
        assert!(
            !never(
                &[
                    "branch.main.mergeoptions\n--no-ff",
                    "branch.main.mergeoptions\n--log"
                ],
                "main"
            ),
            "the last record replaces the one before"
        );
        assert!(
            never(&["branch.a.b.mergeoptions\n--no-ff"], "a.b"),
            "a dotted name"
        );
    }

    /// The commit box's commit keeps another's author on an amend short of
    /// `--reset-author` and when it ends a stopped cherry-pick.
    #[test]
    fn a_commit_needs_the_author_only_where_it_makes_one_of_its_own() {
        assert_eq!(Needs::of_commit(false, false, false), Needs::Both);
        assert_eq!(Needs::of_commit(true, false, false), Needs::Committer);
        assert_eq!(Needs::of_commit(true, true, false), Needs::Both);
        assert_eq!(Needs::of_commit(false, false, true), Needs::Committer);
        assert_eq!(Needs::of_commit(true, true, true), Needs::Both);
        let committer = Recordable {
            author: false,
            committer: true,
        };
        assert!(committer.meets(Needs::Committer));
        assert!(!committer.meets(Needs::Both));
        assert!(Recordable::UNKNOWN.meets(Needs::Both));
    }
}
