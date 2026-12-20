//! Creating and amending commits.
//!
//! Messages travel on stdin (`--file=-`), not in `-m`: Windows bounds
//! argument length. `--cleanup=whitespace` is pinned so a repository's
//! `commit.cleanup` cannot rewrite what the editor showed (a typed `#` line
//! stays).
//!
//! Hooks always run: `--no-verify` is never passed. They do not inherit the
//! message's stdin (git starts them with `no_stdin`), and `pre-commit` runs
//! before git reads the message (v2.43.0 commit.c / hook.c).

use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::oid::Oid;
use crate::process::{GitCommand, GitExecutor};
use crate::repo::RepoInfo;

/// Knobs of one commit invocation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CommitOptions {
    /// Replace the current HEAD commit.
    pub amend: bool,
    /// Permit a commit that changes nothing (`--allow-empty`).
    pub allow_empty: bool,
    /// On amend, take over authorship (`--reset-author`).
    pub reset_author: bool,
}

/// Joins the two fields of a message editor into one commit message:
/// summary, blank line, description ([`split_message`] reads it back). A
/// description with no summary over it opens the message, and is cut as a
/// summary is.
pub fn join_message(subject: &str, body: &str) -> String {
    let subject = subject.trim();
    let body = cleaned(body);
    if subject.is_empty() {
        return body.trim().to_string();
    }
    if body.is_empty() {
        return subject.to_string();
    }
    format!("{subject}\n\n{body}")
}

/// What a save leaves of a text: what git's `--cleanup=whitespace` does
/// (`strbuf_stripspace`) — the blanks at each line's end gone, git's alone,
/// an ideographic space being a letter to it, and of the lines left empty
/// only one between two that are not —, and at the text's very end any white
/// space gone, which git would keep: an ideographic space slipped in there is
/// no description, nor the end of one. An indent is kept, the first line's
/// too: a list or a code block reads by it. The last line's break is left to
/// [`normalized`].
fn cleaned(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut parted = false;
    for line in text.split('\n') {
        let line = line.trim_end_matches([' ', '\t', '\r']);
        if line.is_empty() {
            parted = true;
            continue;
        }
        if !out.is_empty() {
            out.push_str(if parted { "\n\n" } else { "\n" });
        }
        parted = false;
        out.push_str(line);
    }
    out.truncate(out.trim_end().len());
    out
}

/// A message's line endings as the line breaks they are: `\r\n` and a lone
/// `\r` read as `\n`, all a text box keeps of them.
fn line_breaks(message: &str) -> String {
    message.replace("\r\n", "\n").replace('\r', "\n")
}

/// A recorded message as a reader is shown it, in the two fields: the
/// first line, and the rest from past the empty lines that part it from
/// the first — each as written, a subject's indent and a body's own
/// blanks and blank lines kept (デザイン規約
/// §リポジトリの文は原文で描く), its line endings alone read as line
/// breaks. A field a caret comes into takes [`split_message`]'s cut
/// instead, the one a save leaves. Not git's `%s` / `%b`: those take the
/// whole first paragraph as the subject, and the subject field holds one
/// line.
pub fn shown_message(message: &str) -> (String, String) {
    let message = line_breaks(message);
    let (subject, rest) = message.split_once('\n').unwrap_or((&message, ""));
    (
        subject.to_string(),
        rest.trim_start_matches('\n').to_string(),
    )
}

/// Splits a commit message back into the editor's two fields, each as a save
/// of them leaves it ([`join_message`], then git's own cleanup): the first
/// line with anything on it, and the rest without the separating blank line.
pub fn split_message(message: &str) -> (String, String) {
    let message = cleaned(&line_breaks(message));
    let (subject, rest) = message.split_once('\n').unwrap_or((&message, ""));
    let body = rest.strip_prefix('\n').unwrap_or(rest);
    (subject.trim().to_string(), body.to_string())
}

/// Commits the staged content.
///
/// An empty `message` is only valid together with [`CommitOptions::amend`],
/// where it means "keep the existing message" (`--no-edit`).
///
/// An amend of a commit that is itself empty (an `--allow-empty` marker)
/// goes with `--allow-empty`: git refuses an amend whose tree is HEAD^'s
/// otherwise (`You asked to amend … would make it empty`, the whole status
/// on stdout, exit 1), and its own `reword` passes the same — so a
/// message-only amend of an empty HEAD goes through, from the WIP box, the
/// details pane and a plan's reword alike. An amend that would empty a
/// commit with changes is the screen's to refuse before the press
/// ([`amend_would_empty`]). Held by `an_empty_commits_message_is_amended_on_its_own`,
/// `an_amend_empties_only_a_commit_whose_changes_are_staged_back` and
/// `rewording_an_empty_older_commit_replaces_its_message`.
///
/// `held` is what the caller holds the commit to, asked behind the read of
/// HEAD an amend makes, as the last thing before git: its refusal is the
/// answer, git not run.
///
/// Nothing is read back: a second command asking where HEAD landed could
/// fail on its own and report a made commit as failed. The refresh after
/// the write reads it. The one exception is [`amend_checked`], which reads
/// back what its amend replaced, and reports that read's failure though
/// the message was saved.
pub async fn commit(
    executor: &GitExecutor,
    repo: &RepoInfo,
    message: &str,
    options: CommitOptions,
    held: impl Future<Output = Result<(), GitError>>,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    run_commit(executor, repo, message, options, false, held, cancel).await
}

/// [`commit`], its reflog line written whatever the repository's setting
/// where `logged` ([`amend_checked`] reads it back). Where the repository
/// keeps no reflogs that line makes HEAD's and the branch's, and git goes
/// on writing to a reflog that exists whatever the setting: from then on
/// both keep every move — the price of knowing what an amend replaced.
async fn run_commit(
    executor: &GitExecutor,
    repo: &RepoInfo,
    message: &str,
    options: CommitOptions,
    logged: bool,
    held: impl Future<Output = Result<(), GitError>>,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let allow_empty = options.allow_empty
        || (options.amend && head_is_empty(executor, &repo.workdir, cancel).await?);
    // Traced: a hook's no and an ssh signing program's are in git's record,
    // not its words ([`refused_by`]).
    let mut cmd = GitCommand::new().cwd(&repo.workdir).traced();
    if logged {
        cmd = cmd.args(["-c", "core.logAllRefUpdates=true"]);
    }
    let mut cmd = cmd.arg("commit");
    if options.amend {
        cmd = cmd.arg("--amend");
    }
    if allow_empty {
        cmd = cmd.arg("--allow-empty");
    }
    if options.reset_author {
        cmd = cmd.arg("--reset-author");
    }

    if message.trim().is_empty() {
        if !options.amend {
            return Err(GitError::UnexpectedOutput {
                command: "git commit".to_string(),
                message: "refusing to commit with an empty message".to_string(),
            });
        }
        cmd = cmd.arg("--no-edit");
    } else {
        cmd = cmd
            .args(["--cleanup=whitespace", "--file=-"])
            .input(normalized(message));
    }

    held.await?;
    let command = cmd.describe();
    let out = executor.run_unchecked(cmd, cancel).await?;
    if out.code != 0 {
        return Err(refused(command, &out));
    }
    Ok(())
}

/// A commit that was not made, as something to report
/// (デザイン規約 §答えの要らない報せ): refusals this end could answer are
/// taken away before the button can be pressed, so a non-zero exit is
/// something outside saying no ([`refused_by`]).
///
/// Gated before the press: the identity, an empty message, an empty
/// selection, an amend that would leave nothing, an amend during a merge,
/// unmerged paths. The three named refusals are everyday (gitの扱い.md
/// §異常時の扱いの基準): hooks from husky, lefthook or pre-commit, a signing
/// key or agent for verified commits, an IDE's git behind the scenes holding
/// a lock. The rest (an index that cannot be written: the disk) is out of
/// scope and keeps the plain kind.
fn refused(command: String, out: &crate::process::GitOutput) -> GitError {
    crate::report::reported(
        crate::report::WriteReport::local(refused_by(out)),
        command,
        out,
    )
}

/// The hooks whose no stops a commit (builtin/commit.c; `post-commit`'s end
/// changes nothing).
pub(crate) const COMMIT_HOOKS: [&str; 3] = ["pre-commit", "prepare-commit-msg", "commit-msg"];

/// Whether git could not sign: its own words name the signing (`LC_ALL=C`,
/// gpg-interface.c — gpg or gpgsm gave no signature, no ssh key is named or
/// none can be had, the ssh-keygen there cannot sign, the key or the
/// signature could not pass through the temporary file), or — for an ssh
/// signature, whose program's failure git passes on as that program's words
/// alone (`sign_buffer_ssh`) — the program (`-Y sign`) ended non-zero in its
/// trace. git's own `failed to write commit object` is no evidence: it says
/// the same when the object cannot be written. The words count in git's own
/// diagnostics alone (`relied_messages::diagnostics`): a replay
/// (`sequencer::run`) prints the subject of the commit it stopped on too.
pub(crate) fn signing_failed(said: &str, trace: &crate::process::Trace) -> bool {
    crate::relied_messages::SIGNING_FAILED.diagnosed_in(said) || trace.ssh_signer_failed()
}

/// Which of the outside's refusals a failed `git commit` was, as far as git
/// said or recorded it. A hook first, by its end in git's trace — git adds
/// nothing of its own to a hook's no, and the hook's own output, which may
/// carry a lock's or a signer's words, lands among git's: the index's lock
/// is taken before the hooks run, the signing and the ref's lock after them
/// all. Then a signing failure in git's own words (or an ssh signer's end,
/// [`signing_failed`]) and a lock git named. The rest is git's words to
/// explain (`git turned it down`). The warning and `hint:` 2.55's
/// `core.commentChar=auto` puts ahead every time change none of it. Net:
/// the four `refused_commit` tests of `commit_integration`.
fn refused_by(out: &crate::process::GitOutput) -> crate::report::ReportKind {
    use crate::report::ReportKind;
    let said = out.stderr_utf8();
    if out.trace.hook_failed(&COMMIT_HOOKS) {
        ReportKind::CommitHook
    } else if signing_failed(&said, &out.trace) {
        ReportKind::CommitUnsigned
    } else if crate::report::lock_taken(&said) {
        ReportKind::CommitLocked
    } else {
        ReportKind::Commit
    }
}

/// Reads HEAD's message, for prefilling an amend editor. `None` on an
/// unborn branch.
pub async fn head_message(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Option<String>, GitError> {
    let message = head_log(executor, workdir, "%B", cancel).await?;
    Ok(message.map(|m| m.trim_end_matches('\n').to_string()))
}

/// HEAD's author, twice: as git recorded it, which an amend keeps and
/// `--reset-author` replaces — the spelling that replacing names — and as
/// `.mailmap` spells it (`%aN` / `%aE`), the graph's and the details pane's,
/// which faces are drawn from. `oid` is the commit it is the author of;
/// `None` in the empty answer an unborn HEAD gets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeadAuthor {
    pub oid: Option<Oid>,
    pub name: String,
    pub email: String,
    pub shown_name: String,
    pub shown_email: String,
}

/// Reads HEAD's author ([`HeadAuthor`]). `None` on an unborn branch.
pub async fn head_author(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Option<HeadAuthor>, GitError> {
    let format = "%H%x00%an%x00%ae%x00%aN%x00%aE";
    let Some(text) = head_log(executor, workdir, format, cancel).await? else {
        return Ok(None);
    };
    let unexpected = || GitError::UnexpectedOutput {
        command: "git log -1".to_string(),
        message: "the commit and its author's spellings are not NUL-separated".to_string(),
    };
    let mut fields = text.trim_end_matches('\n').splitn(5, '\0');
    let mut field = || fields.next().map(str::to_string).ok_or_else(unexpected);
    let oid = Oid::from_hex_str(&field()?).map_err(|_| unexpected())?;
    Ok(Some(HeadAuthor {
        oid: Some(oid),
        name: field()?,
        email: field()?,
        shown_name: field()?,
        shown_email: field()?,
    }))
}

/// HEAD's commit through `git log -1 --format=<format>`; `None` on an
/// unborn branch.
async fn head_log(
    executor: &GitExecutor,
    workdir: &Path,
    format: &str,
    cancel: &CancellationToken,
) -> Result<Option<String>, GitError> {
    // Asked first, so a failure of the log read below stays a failure.
    let probe = GitCommand::new().cwd(workdir).answers_by_code(1).args([
        "rev-parse",
        "--verify",
        "--quiet",
        "HEAD",
    ]);
    if executor.run_unchecked(probe, cancel).await?.code != 0 {
        return Ok(None);
    }
    let format = format!("--format={format}");
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["log", "-1", format.as_str()]);
    Ok(Some(
        executor.run(cmd, cancel).await?.stdout_utf8().into_owned(),
    ))
}

/// The commit an amend of `from`'s message made, on the first-parent line of
/// `on` (a branch's full ref, or `HEAD`): the one there with `from`'s
/// parents that is not `from`. An amend keeps the parents, and on one
/// first-parent line no two commits share them, so the answer is exact
/// whatever was committed on top since. `None` where `on` no longer holds
/// such a commit (reset elsewhere, or back to `from`).
///
/// One walk: `from` is a tip of its own, and `^from^@` stops both at its
/// parents, so `from` comes out once with its parents beside it and the
/// line of `on` down to them (all of it for a root, which has none).
pub async fn reworded(
    executor: &GitExecutor,
    workdir: &Path,
    from: &Oid,
    on: &str,
    cancel: &CancellationToken,
) -> Result<Option<Oid>, GitError> {
    let from = from.to_hex();
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args([
            "rev-list",
            "--first-parent",
            "--parents",
            "--end-of-options",
            on,
        ])
        .arg(&from)
        .arg(format!("^{from}^@"));
    let out = executor.run(cmd, cancel).await?;
    let text = out.stdout_utf8();
    let lines: Vec<Vec<&str>> = text
        .lines()
        .map(|line| line.split_whitespace().collect())
        .collect();
    let Some(parents) = lines
        .iter()
        .find(|words| words.first() == Some(&from.as_str()))
        .map(|words| &words[1..])
    else {
        return Ok(None);
    };
    let found = lines.iter().find_map(|words| {
        let (commit, its) = words.split_first()?;
        (*commit != from && its == parents).then_some(*commit)
    });
    Ok(found.and_then(|commit| Oid::from_hex_str(commit).ok()))
}

/// What an amend meant for one commit did ([`amend_checked`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Amended {
    /// It rewrote the commit meant.
    Meant,
    /// A commit landed between the caller's read of the tip and git's own,
    /// and the amend rewrote that one: the ref is put back on it, for the
    /// caller to reword the commit meant under it, as a replay.
    PutBack,
}

/// `git commit --amend` of `meant`, the tip the caller read on `on` (a
/// branch's full ref, or `HEAD`). git reads the tip again itself, so a
/// commit that lands between the two reads is the one amended. The ref's
/// reflog says what the amend replaced — the value before the amend's own
/// line, which the amend writes whatever the repository's setting
/// ([`run_commit`]) —, and anything but `meant` is put back:
/// compare-and-swap on the amend's commit, so a tip moved again since is
/// refused, not overwritten — that `update-ref`'s failure is the answer,
/// the message saved on the commit that landed.
///
/// A read of the reflog that fails is the answer too, though the message
/// was saved ([`commit`], whose `held` this takes for it).
pub async fn amend_checked(
    executor: &GitExecutor,
    repo: &RepoInfo,
    meant: &Oid,
    on: &str,
    message: &str,
    held: impl Future<Output = Result<(), GitError>>,
    cancel: &CancellationToken,
) -> Result<Amended, GitError> {
    let options = CommitOptions {
        amend: true,
        ..Default::default()
    };
    run_commit(executor, repo, message, options, true, held, cancel).await?;
    match amend_line(executor, &repo.workdir, on, meant, cancel).await? {
        Took::Meant => Ok(Amended::Meant),
        Took::Other { made, replaced } => {
            put_back(executor, &repo.workdir, on, &replaced, &made, cancel).await?;
            Ok(Amended::PutBack)
        }
    }
}

/// What an amend took, by its line in the reflog ([`amend_line`]).
enum Took {
    /// The commit meant.
    Meant,
    /// `replaced`, landed since the caller's read; `made` is the amend's.
    Other { made: Oid, replaced: Oid },
}

/// How many of a ref's newest reflog lines [`amend_line`] reads first: the
/// amend's own and the one under it, with room for what lands around them.
const AMEND_WINDOW: usize = 8;

/// The amend's own line in `on`'s reflog ([`amend_at`]), and what it
/// replaced: the value of the line under it, or — where the amend's line
/// is the oldest of the log — `on@{n}` one past it, which past the log's
/// end is the value the oldest line replaced. One `log --walk-reflogs` of
/// the newest lines answers the common case; the whole log is read only
/// where `meant`'s line is further down, and the `rev-parse` only where
/// the log begins with the amend's line.
async fn amend_line(
    executor: &GitExecutor,
    workdir: &Path,
    on: &str,
    meant: &Oid,
    cancel: &CancellationToken,
) -> Result<Took, GitError> {
    let mut lines = reflog(executor, workdir, on, Some(AMEND_WINDOW), cancel).await?;
    let mut placed = amend_at(&lines, meant, lines.len() < AMEND_WINDOW);
    if placed == Placed::Further {
        lines = reflog(executor, workdir, on, None, cancel).await?;
        placed = amend_at(&lines, meant, true);
    }
    let Placed::At(at) = placed else {
        return Ok(Took::Meant);
    };
    let made = lines[at].set;
    let replaced = match lines.get(at + 1) {
        Some(under) => under.set,
        None => {
            let before = format!("{on}@{{{}}}", at + 1);
            let cmd =
                GitCommand::new()
                    .cwd(workdir)
                    .args(["rev-parse", "--verify", before.as_str()]);
            let out = executor.run(cmd, cancel).await?;
            Oid::from_hex_str(out.stdout_utf8().trim()).map_err(|_| GitError::UnexpectedOutput {
                command: format!("git rev-parse --verify {before}"),
                message: "a commit was expected".to_string(),
            })?
        }
    };
    if replaced == *meant {
        Ok(Took::Meant)
    } else {
        Ok(Took::Other { made, replaced })
    }
}

/// One line of a ref's reflog: the value it set, and whether git wrote it
/// for an amend (`commit (amend): <subject>`, as the discard log reads it —
/// `discards::moves`; the subject is git's to word, whitespace folded and
/// a `commit-msg` hook's rewrite taken, so only the start is read).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ReflogLine {
    set: Oid,
    amend: bool,
}

/// `on`'s reflog, newest first: its `limit` newest lines, or all of them.
async fn reflog(
    executor: &GitExecutor,
    workdir: &Path,
    on: &str,
    limit: Option<usize>,
    cancel: &CancellationToken,
) -> Result<Vec<ReflogLine>, GitError> {
    let mut cmd = GitCommand::new()
        .cwd(workdir)
        .args(["log", "--walk-reflogs", "--format=%H %gs"]);
    if let Some(limit) = limit {
        cmd = cmd.arg(format!("--max-count={limit}"));
    }
    let cmd = cmd.args(["--end-of-options", on]);
    let out = executor.run(cmd, cancel).await?;
    out.stdout_utf8()
        .lines()
        .map(|entry| {
            let (hex, subject) = entry.split_once(' ').unwrap_or((entry, ""));
            let set = Oid::from_hex_str(hex).map_err(|_| GitError::UnexpectedOutput {
                command: format!("git log --walk-reflogs {on}"),
                message: "a reflog line starts with no commit".to_string(),
            })?;
            Ok(ReflogLine {
                set,
                amend: subject.starts_with("commit (amend):"),
            })
        })
        .collect()
}

/// Where [`amend_at`] found the amend's line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Placed {
    /// At this place, newest first.
    At(usize),
    /// Nowhere above `meant`'s line: git writes no line for a ref it leaves
    /// where it was, so the amend remade `meant` itself (the same tree,
    /// message and second).
    Unmoved,
    /// `meant`'s line is not among the lines read, and the log goes on.
    Further,
}

/// The amend's line among `lines` (newest first; `whole` where they are
/// the whole log): the oldest amend line above the newest line that set
/// the ref on `meant`, which is the one the caller read the tip off. Not
/// the newest amend line: a `post-commit` hook that amends again writes
/// one above it. Where no line sets `meant` and the log is whole, it began
/// since — the amend's own line made it where the repository keeps no
/// reflogs — and the oldest amend line of all is the one.
fn amend_at(lines: &[ReflogLine], meant: &Oid, whole: bool) -> Placed {
    let read = lines.iter().position(|line| line.set == *meant);
    if read.is_none() && !whole {
        return Placed::Further;
    }
    let above = read.unwrap_or(lines.len());
    match lines[..above].iter().rposition(|line| line.amend) {
        Some(at) => Placed::At(at),
        None => Placed::Unmoved,
    }
}

/// Puts `on` back on `replaced` from `made`, and only from `made`.
async fn put_back(
    executor: &GitExecutor,
    workdir: &Path,
    on: &str,
    replaced: &Oid,
    made: &Oid,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let mut cmd = GitCommand::new().cwd(workdir).args([
        "update-ref",
        "-m",
        "reword: put back the commit an amend took in place of the one meant",
    ]);
    if on == "HEAD" {
        cmd = cmd.arg("--no-deref");
    }
    let cmd = cmd.args([on.to_string(), replaced.to_hex(), made.to_hex()]);
    executor.run(cmd, cancel).await?;
    Ok(())
}

/// Whether HEAD changes nothing against its first parent (the empty tree
/// for a root commit) — a marker made with `--allow-empty`. A merge
/// answers true too (`diff-tree` shows nothing for one unasked), which
/// costs nothing: git amends a merge whatever its tree.
async fn head_is_empty(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args([
            "diff-tree",
            "--quiet",
            "--no-commit-id",
            "--root",
            "-r",
            "HEAD",
            "--",
        ])
        .answers_by_code(1);
    let out = executor.run_unchecked(cmd, cancel).await?;
    match out.code {
        0 => Ok(true),
        1 => Ok(false),
        _ => Err(out.failed()),
    }
}

/// Whether amending HEAD now would leave it changing nothing: what is
/// staged takes back everything HEAD changed, so the index's tree is
/// HEAD's first parent's. git refuses that amend, so the screen refuses
/// it first: the app's `RepoTab.amendEmpties` lowers both the commit
/// button and the details pane's save (rewording HEAD is a `commit
/// --amend` too, and takes what is staged with it). When to ask again is
/// core's (`RepoSession::watch_amend`). A message-only amend of an empty
/// HEAD is not this one ([`commit`] lets it through). A root commit
/// answers false: emptying one means taking every file out of the index.
/// Compared as trees, modes included, so a mode is a change: an amend of
/// a HEAD that changed only a mode, or one staging only a mode, goes
/// through.
pub async fn amend_would_empty(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let parent = GitCommand::new().cwd(workdir).answers_by_code(1).args([
        "rev-parse",
        "--verify",
        "--quiet",
        "HEAD~1",
    ]);
    if executor.run_unchecked(parent, cancel).await?.code != 0 {
        return Ok(false);
    }
    if head_is_empty(executor, workdir, cancel).await? {
        return Ok(false);
    }
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["diff-index", "--cached", "--quiet", "HEAD~1", "--"])
        .answers_by_code(1);
    let out = executor.run_unchecked(cmd, cancel).await?;
    match out.code {
        0 => Ok(true),
        1 => Ok(false),
        _ => Err(out.failed()),
    }
}

/// The commit HEAD points at.
pub async fn head_oid(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Oid, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["rev-parse", "--verify", "HEAD"]);
    let out = executor.run(cmd, cancel).await?;
    Oid::from_hex(out.stdout_utf8().trim().as_bytes()).map_err(|_| GitError::UnexpectedOutput {
        command: "git rev-parse --verify HEAD".to_string(),
        message: out.stdout_utf8().trim().to_string(),
    })
}

/// Whether `tip` (`HEAD`, or a branch's full ref) can reach `oid` — the
/// commit is the tip itself or something it was built on: a push of that
/// tip then fast-forwards a remote branch standing on `oid`.
pub async fn is_in_history(
    executor: &GitExecutor,
    workdir: &Path,
    oid: &Oid,
    tip: &str,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["merge-base", "--is-ancestor"])
        .arg(oid.to_hex())
        .arg(tip)
        .answers_by_code(1);
    let out = executor.run_unchecked(cmd, cancel).await?;
    match out.code {
        0 => Ok(true),
        1 => Ok(false),
        _ => Err(out.failed()),
    }
}

/// The commits `one` and `other` name — two ends a write holds to
/// (`session::MoveSeen`). One `rev-parse --verify` each: without
/// `--verify`, rev-parse echoes `--end-of-options` back among the commits.
pub async fn two_commits(
    executor: &GitExecutor,
    workdir: &Path,
    one: &str,
    other: &str,
    cancel: &CancellationToken,
) -> Result<(Oid, Oid), GitError> {
    let commit = |rev: &str| {
        let cmd = GitCommand::new()
            .cwd(workdir)
            .args(["rev-parse", "--verify", "--end-of-options"])
            .arg(format!("{rev}^{{commit}}"));
        async move {
            let out = executor.run(cmd, cancel).await?;
            Oid::from_hex_str(out.stdout_utf8().trim()).map_err(|_| GitError::UnexpectedOutput {
                command: "git rev-parse --verify".to_string(),
                message: "a commit was expected".to_string(),
            })
        }
    };
    Ok((commit(one).await?, commit(other).await?))
}

/// How many commits `rev` reaches that `tip` does not — what a force push
/// of `tip` would take off the far side (デザイン規約 §相手の履歴を置き換える),
/// or what a branch `rev` moved onto `tip` would lose. Only asked when
/// `rev` is here to walk. The `--` keeps git from statting the range as a
/// path (`edge_strings::a_range_of_names_on_the_wall_is_counted_not_statted`).
pub async fn count_beyond(
    executor: &GitExecutor,
    workdir: &Path,
    rev: &str,
    tip: &str,
    cancel: &CancellationToken,
) -> Result<u32, GitError> {
    let range = format!("{tip}..{rev}");
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["rev-list", "--count"])
        .arg(&range)
        .arg("--");
    let out = executor.run(cmd, cancel).await?;
    out.stdout_utf8()
        .trim()
        .parse()
        .map_err(|_| GitError::UnexpectedOutput {
            command: format!("git rev-list --count {range}"),
            message: "a count was expected".to_string(),
        })
}

/// Normalizes editor text for git: LF line ends and exactly one trailing
/// newline. `--cleanup=whitespace` handles the rest. A plan's rewords go
/// through it too (`sequencer::run`).
pub(crate) fn normalized(message: &str) -> String {
    let mut text = line_breaks(message);
    while text.ends_with('\n') {
        text.pop();
    }
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refusing;

    /// The executor cannot run anything, so a commit that reached for git
    /// would fail on the spawn rather than come back as this refusal.
    #[tokio::test]
    async fn an_empty_message_is_refused_for_a_new_commit_without_asking_git() {
        let (exec, asked) = refusing::git();
        let repo = refusing::repo();

        commit(
            &exec,
            &repo,
            "   \n\n",
            CommitOptions::default(),
            std::future::ready(Ok(())),
            &CancellationToken::new(),
        )
        .await
        .expect_err("an empty message is refused");

        assert_eq!(asked.count(), 0, "nothing was asked of git");
    }

    #[test]
    fn the_two_editor_fields_join_with_a_blank_line() {
        assert_eq!(join_message("subject", "body"), "subject\n\nbody");
        assert_eq!(join_message("  subject  ", "  "), "subject");
        assert_eq!(join_message("", "body only"), "body only");
        assert_eq!(join_message("", ""), "");
    }

    /// A description opening on an indented list keeps that indent: the
    /// lines under it would read as nested otherwise. With no summary its
    /// first line is the message's, and a first line has none.
    #[test]
    fn a_descriptions_first_line_keeps_its_indent() {
        assert_eq!(
            join_message("subject", "  - a\n  - b"),
            "subject\n\n  - a\n  - b"
        );
        assert_eq!(
            join_message("subject", "\n\n  - a\n  - b\n  \n"),
            "subject\n\n  - a\n  - b",
            "the blank lines around it go"
        );
        assert_eq!(join_message("", "  - a\n  - b"), "- a\n  - b");
    }

    #[test]
    fn a_message_splits_back_into_the_fields_it_came_from() {
        assert_eq!(
            split_message("subject\n\nbody\nmore"),
            ("subject".to_string(), "body\nmore".to_string())
        );
        assert_eq!(
            split_message("subject only\n"),
            ("subject only".to_string(), String::new())
        );
        // git's own log output arrives with CRLF on Windows checkouts.
        assert_eq!(
            split_message("subject\r\n\r\nbody\r\n"),
            ("subject".to_string(), "body".to_string())
        );
        assert_eq!(
            split_message("subject\nrun-on"),
            ("subject".to_string(), "run-on".to_string())
        );
        assert_eq!(
            split_message("subject\r\rbody\rmore"),
            ("subject".to_string(), "body\nmore".to_string()),
            "a lone CR is a line break too, as it is shown"
        );
    }

    /// git's `--cleanup=whitespace`, which every save goes through: the
    /// blanks at a line's end, the empty lines around the message and all
    /// but one of a run between two lines go, an indent stays. The blanks
    /// are git's alone — an ideographic space is a letter to it — but at the
    /// description's end, where any white space goes before git is handed it.
    #[test]
    fn a_message_is_taken_into_the_fields_as_a_save_leaves_it() {
        let fields = |subject: &str, body: &str| (subject.to_string(), body.to_string());
        assert_eq!(
            split_message("s  \n\n \n  a \t\n\n\t\n\n  b\n\n"),
            fields("s", "  a\n\n  b")
        );
        assert_eq!(
            split_message("\n \ns\n\nb"),
            fields("s", "b"),
            "the summary is the first line with anything on it"
        );
        assert_eq!(
            split_message("s\n\n一行目\u{3000}\n\u{3000}\n二行目"),
            fields("s", "一行目\u{3000}\n\u{3000}\n二行目")
        );
        assert_eq!(join_message("s", "a  \n\n \n\nb"), "s\n\na\n\nb");
        assert_eq!(join_message("", "\n  a  \n\n\nb"), "a\n\nb");

        for ended in ["b\u{3000}", "b\u{a0}\n", "b\n\u{3000}\n\n"] {
            assert_eq!(join_message("s", ended), "s\n\nb", "{ended:?}");
            let recorded = format!("s\n\n{ended}");
            assert_eq!(split_message(&recorded), fields("s", "b"), "{ended:?}");
        }
        assert_eq!(join_message("s", "\u{3000}"), "s", "no description");
        assert_eq!(split_message("s\n\n\u{3000}"), fields("s", ""));
    }

    #[test]
    fn a_message_is_shown_as_written_but_for_its_line_endings() {
        let shown = shown_message;
        assert_eq!(
            shown("    indented subject\n\n\n  The body.   \n\nlast"),
            (
                "    indented subject".to_string(),
                "  The body.   \n\nlast".to_string()
            ),
            "the indent, the blanks and the body's own blank line stay"
        );
        assert_eq!(
            shown("subject\r\n\r\nbody\r\nmore"),
            ("subject".to_string(), "body\nmore".to_string()),
            "CRLF is a line break"
        );
        assert_eq!(
            shown("subject\r\rbody"),
            ("subject".to_string(), "body".to_string()),
            "so is a lone CR"
        );
        assert_eq!(
            shown("subject only"),
            ("subject only".to_string(), String::new())
        );
        assert_eq!(
            shown("subject\nrun-on"),
            ("subject".to_string(), "run-on".to_string())
        );
    }

    #[test]
    fn join_and_split_round_trip() {
        for body in ["b1\nb2", "  - b1\n  - b2", "    code\n\n  b2", ""] {
            let fields = ("s".to_string(), body.to_string());
            assert_eq!(split_message(&join_message(&fields.0, body)), fields);
        }
    }

    #[test]
    fn normalizes_line_endings_and_trailing_newline() {
        assert_eq!(
            normalized("subject\r\n\r\nbody\r\n\n\n"),
            "subject\n\nbody\n"
        );
        assert_eq!(normalized("subject\r\rbody\r"), "subject\n\nbody\n");
        assert_eq!(normalized("subject"), "subject\n");
    }

    #[test]
    fn keeps_interior_blank_lines() {
        assert_eq!(normalized("a\n\n\nb"), "a\n\n\nb\n");
    }

    fn id(digit: char) -> Oid {
        Oid::from_hex_str(&digit.to_string().repeat(40)).expect("an id")
    }

    /// A line of the reflog, as `reflog` reads `%H %gs`.
    fn line(digit: char, subject: &str) -> ReflogLine {
        ReflogLine {
            set: id(digit),
            amend: subject.starts_with("commit (amend):"),
        }
    }

    /// The shapes 2.55 writes, newest first. `1…` is the commit the caller
    /// read on the tip.
    #[test]
    fn the_amends_line_is_the_oldest_amend_above_the_line_the_tip_was_read_off() {
        let meant = id('1');
        let at = |lines: &[ReflogLine], whole: bool| amend_at(lines, &meant, whole);
        let plain = [
            line('a', "commit (amend): new words"),
            line('1', "commit: old words"),
        ];
        assert_eq!(at(&plain, true), Placed::At(0));
        let landed_between = [
            line('a', "commit (amend): new words"),
            line('2', "commit: landed"),
            line('1', "commit: old words"),
        ];
        assert_eq!(at(&landed_between, true), Placed::At(0));
        let landed_after = [
            line('3', "commit: landed after"),
            line('a', "commit (amend): new words"),
            line('1', "commit: old words"),
        ];
        assert_eq!(at(&landed_after, true), Placed::At(1));
        let amended_again_by_a_hook = [
            line('b', "commit (amend): new words, signed off"),
            line('a', "commit (amend): new words"),
            line('1', "commit (amend): old words"),
            line('4', "commit: older words"),
        ];
        assert_eq!(
            at(&amended_again_by_a_hook, true),
            Placed::At(1),
            "the hook's amend is newer; `meant`'s own amend line is older"
        );
        let an_older_amend_of_meant = [
            line('a', "commit (amend): new words"),
            line('2', "commit: landed"),
            line('1', "reset: moving to 1111111"),
            line('5', "commit (amend): undone"),
            line('1', "commit: old words"),
        ];
        assert_eq!(
            at(&an_older_amend_of_meant, true),
            Placed::At(0),
            "the newest line holding `meant` is the one read"
        );
    }

    /// git writes no line for a ref left where it was: an amend that
    /// remade `meant` itself leaves none above `meant`'s, and none at all
    /// where the repository keeps no reflog.
    #[test]
    fn no_amend_line_above_the_tip_read_is_an_amend_that_moved_nothing() {
        let meant = id('1');
        let unmoved = [line('1', "commit: old words"), line('6', "commit: root")];
        assert_eq!(amend_at(&unmoved, &meant, true), Placed::Unmoved);
        assert_eq!(amend_at(&[], &meant, true), Placed::Unmoved);
    }

    /// The log began with the amend's own line (no reflogs kept before):
    /// no line holds `meant`, and the amend's is the oldest of all.
    #[test]
    fn a_log_begun_since_holds_the_amends_line_last() {
        let meant = id('1');
        let begun = [
            line('3', "commit: landed after"),
            line('a', "commit (amend): new words"),
        ];
        assert_eq!(amend_at(&begun, &meant, true), Placed::At(1));
    }

    /// A window cut before `meant`'s line says nothing yet.
    #[test]
    fn a_window_without_the_tip_read_asks_for_the_rest() {
        let meant = id('1');
        let cut = [line('3', "commit: landed"), line('a', "commit (amend): w")];
        assert_eq!(amend_at(&cut, &meant, false), Placed::Further);
    }
}
