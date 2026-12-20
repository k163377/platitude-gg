//! What a git invocation is, before it runs: the command builder, its
//! time budget, what it returned, and the observer that watches it.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::slots::Pace;
use super::trace::Trace;
use crate::operation::OperationId;

/// The prefix of [`literal_pathspec`].
const LITERAL: &str = ":(literal)";

/// Wraps a path so git reads it back as that exact path (a file really
/// named `:(glob)x` has to round-trip, and a `*` or `?` in a name would
/// read as a glob). Only for arguments git parses as pathspecs: `git diff
/// --no-index` takes filenames, which go in bare.
pub fn literal_pathspec(path: &str) -> String {
    format!("{LITERAL}{path}")
}

/// How many bytes of paths one command line is given ([`path_batches`]):
/// under the 32767 characters Windows starts no process past, with room for
/// git's own words. A byte is at most one UTF-16 unit, so a path is never
/// longer there than here.
const PATH_BYTES: usize = 24_000;

/// `paths` cut into runs one git command line holds each, in their order,
/// where they go as arguments; a list on stdin (`update-index -z --stdin`)
/// has no such limit. A path past the budget on its own still goes, alone;
/// no paths is no run.
///
/// Cut by length, not by count — two hundred deep paths pass the limit, and
/// the git is then not started at all — with each path counted as a
/// [`literal_pathspec`], whichever way it is spelled. Runs stay large
/// because the process is most of the price
/// (ci/baseline/code-costs-windows-x64.md, `eol::attrs`).
///
/// Not for the command that carries out a selection (`stage::stage_paths`,
/// `stage::discard_rows`, `conflict::take_side`, `stash::push`): it names
/// what was chosen whole, past the limit too (user decision — P3-確認事項
/// §触らないと決めたもの). What the app runs around it is cut, over the same
/// paths as well: the copy a discard takes first (`discards::copy_work`).
pub fn path_batches<P: AsRef<str>>(paths: &[P]) -> impl Iterator<Item = &[P]> {
    let mut rest = paths;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let mut bytes = 0;
        let held = rest
            .iter()
            .take_while(|path| {
                bytes += LITERAL.len() + path.as_ref().len() + 1;
                bytes <= PATH_BYTES
            })
            .count();
        let (batch, later) = rest.split_at(held.max(1));
        rest = later;
        Some(batch)
    })
}

/// Quotes an argument the way a POSIX shell would need it, so a command
/// read out of a log can be pasted back unchanged.
///
/// The result carries no control character: the command log draws a
/// command as one row and copies it as one line, its columns cut by tabs
/// (the app's `models/commands/selection.rs`). An argument holding one — a
/// `-m` message of several paragraphs, a tab — is spelled in `$'…'` with
/// the character escaped (POSIX.1-2024 dollar-single-quotes, which bash and
/// zsh read); `'…'` would carry it raw, its row running over the next and
/// its copy split one command over several lines.
pub(super) fn shell_quote(arg: &str) -> std::borrow::Cow<'_, str> {
    let plain = !arg.is_empty()
        && arg.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'/' | b'.' | b'=' | b':' | b'+')
        });
    if plain {
        return std::borrow::Cow::Borrowed(arg);
    }
    if !arg.chars().any(char::is_control) {
        return std::borrow::Cow::Owned(format!("'{}'", arg.replace('\'', r"'\''")));
    }
    let mut spelled = String::from("$'");
    for c in arg.chars() {
        match c {
            '\n' => spelled.push_str(r"\n"),
            '\t' => spelled.push_str(r"\t"),
            '\r' => spelled.push_str(r"\r"),
            '\\' | '\'' => {
                spelled.push('\\');
                spelled.push(c);
            }
            // Three octal digits a byte: a shorter escape would take a
            // digit that follows it.
            c if c.is_control() => {
                for byte in c.encode_utf8(&mut [0; 4]).bytes() {
                    spelled.push_str(&format!("\\{byte:03o}"));
                }
            }
            c => spelled.push(c),
        }
    }
    spelled.push('\'');
    std::borrow::Cow::Owned(spelled)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandEnd {
    /// The process ran and returned this code (`-1` = killed by a signal).
    Exited(i32),
    /// The code is the answer the command named (`merge-base
    /// --is-ancestor` says "no" with 1), or such a command's 0 — so the log
    /// can tell an answer-shaped read from a plain success.
    Answered(i32),
    TimedOut,
    Cancelled,
    /// git never started, or the pipes died under it; the message says why.
    Failed,
}

impl CommandEnd {
    /// Whether git itself said no. A cancel was this window's doing, and a
    /// code the command named as an answer is an answer.
    pub(crate) fn said_no(self) -> bool {
        match self {
            Self::Exited(code) => code != 0,
            Self::TimedOut | Self::Failed => true,
            Self::Answered(_) | Self::Cancelled => false,
        }
    }
}

/// What the command log keeps of one handle's invocations.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Kept {
    /// Every one of them, as a row: the commands the reader asked for.
    Asked,
    /// The reads a session makes on its own, kept only while background
    /// reads are switched on: a poll tick's commands would bury what
    /// somebody did.
    #[default]
    Unasked,
    /// The same, except that a git which said no leaves its row anyway:
    /// the fetches nobody asked for (the panel a failure raises must hold
    /// the command that raised it).
    UnaskedUnlessItFails,
}

/// Watches every git invocation, for the command log.
///
/// Called from tokio worker threads, on every command's hot path:
/// implementations return at once.
pub trait CommandObserver: Send + Sync + 'static {
    /// Whether this handle's invocations are kept at all. Asked before the
    /// strings are built, so unrecorded timer reads cost nothing.
    fn records(&self, kept: Kept) -> bool;

    /// A command was asked for; its end is reported under the returned id.
    /// `display` is the log line, `full` the same with the fixed
    /// configuration and environment spelled out, to paste into a terminal.
    /// `operation` is the write it runs under
    /// ([`super::GitExecutor::under`]), `None` for a read.
    fn started(&self, display: &str, full: &str, kept: Kept, operation: Option<OperationId>)
    -> u64;

    /// `waited_ms` is the queue wait for a slot (`super::slots`),
    /// `elapsed_ms` spawn to reap — apart, so a slow answer reads as a
    /// slow git or a busy application. A command cancelled in the queue ends
    /// `Cancelled` with nothing run; one that ends before it, on the folder
    /// git was to start in, has what that took for its `elapsed_ms`.
    fn finished(&self, id: u64, end: CommandEnd, waited_ms: u64, elapsed_ms: u64, message: &str);

    /// git said no to an invocation this observer does not record
    /// ([`Self::records`]): all its row would hold, for an observer that may
    /// yet be asked for it (`session::feed`). Told only then, so the strings
    /// cost nothing on a read that went well.
    fn said_no_unrecorded(&self, _run: UnrecordedNo<'_>) {}
}

/// An invocation the observer does not record and git said no to
/// ([`CommandObserver::said_no_unrecorded`]), its fields as
/// [`CommandObserver::started`] and [`CommandObserver::finished`] take them.
#[derive(Debug, Clone, Copy)]
pub struct UnrecordedNo<'a> {
    pub display: &'a str,
    pub full: &'a str,
    pub end: CommandEnd,
    pub waited_ms: u64,
    pub elapsed_ms: u64,
    pub message: &'a str,
}

/// A command's time budget. `Stock` is resolved by the executor, so a test
/// harness can lift it in one place. Not comparable on purpose:
/// `At(DEFAULT_TIMEOUT)` and `Stock` resolve alike, so `==` would answer
/// the wrong question.
#[derive(Debug, Clone, Copy)]
pub(super) enum TimeBudget {
    Stock,
    At(Duration),
    Never,
}

/// What a command reads on stdin ([`GitCommand::input`]): the caller's
/// buffer taken as it is, which a clone hands on rather than copies. Never
/// printed — `Debug` says its size alone.
#[derive(Clone)]
pub struct Input(Arc<Vec<u8>>);

impl Input {
    pub(super) fn bytes(&self) -> &[u8] {
        &self.0
    }
}

impl From<Vec<u8>> for Input {
    fn from(bytes: Vec<u8>) -> Self {
        Self(Arc::new(bytes))
    }
}

impl From<String> for Input {
    fn from(text: String) -> Self {
        Self::from(text.into_bytes())
    }
}

impl std::fmt::Debug for Input {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Input({} bytes)", self.0.len())
    }
}

#[derive(Debug, Clone)]
pub struct GitCommand {
    pub(super) args: Vec<OsString>,
    pub(super) cwd: Option<PathBuf>,
    pub(super) timeout: TimeBudget,
    /// Applied after the fixed environment (`FIXED_ENV`), so it overrides.
    pub(super) env: Vec<(OsString, OsString)>,
    /// What git reads on stdin ([`Self::input`]); without it, a closed one.
    pub(super) input: Option<Input>,
    /// The non-zero exit code this command answers by, where it has one.
    pub(super) answer_code: Option<i32>,
    /// What git says when that code is no answer after all
    /// ([`Self::except_when_it_says`]).
    pub(super) not_an_answer: Option<crate::relied_messages::Relied>,
    /// The same as a reading of what git said and recorded, where no one
    /// phrase tells it ([`Self::except_when`]).
    pub(super) not_an_answer_when: Option<fn(&str, &Trace) -> bool>,
    /// Whether a failed row in the log carries stdout too ([`Self::logs_stdout`]).
    pub(super) logs_stdout: bool,
    /// Whether git's trace of the programs it ran is kept ([`Self::traced`]).
    pub(super) traced: bool,
    /// Which share of the slots it waits for ([`super::slots`]).
    pub(super) pace: Pace,
    /// How long git may print nothing before the run is said to have
    /// stalled ([`Self::silent_after`]).
    pub(super) silence: Option<Duration>,
}

impl GitCommand {
    pub fn new() -> Self {
        Self {
            args: Vec::new(),
            cwd: None,
            timeout: TimeBudget::Stock,
            env: Vec::new(),
            input: None,
            answer_code: None,
            not_an_answer: None,
            not_an_answer_when: None,
            logs_stdout: false,
            traced: false,
            pace: Pace::Here,
            silence: None,
        }
    }

    /// Marks a command paced by something other than this machine (a
    /// network peer, a credential prompt, a person in another program), so
    /// its slot is outside the click's reserve ([`super::slots::Pace`]).
    pub fn paced_elsewhere(mut self) -> Self {
        self.pace = Pace::Elsewhere;
        self
    }

    /// Marks the exit code this command answers with, so the command log
    /// keeps the row without raising itself (デザイン規約 §git が言ったことを読む場所).
    /// Named per command: a code means what its command says it means.
    pub fn answers_by_code(mut self, code: i32) -> Self {
        self.answer_code = Some(code);
        self
    }

    /// Marks the words with which the [`Self::answers_by_code`] code is a
    /// refusal after all, on stderr — where a command answers and refuses
    /// with one code (a rebase stops with 1, and from 2.47 git refuses its
    /// `pre-rebase` hook's no with 1 too). The row is then a failure with
    /// git's words under it, which a report sends the reader to.
    pub(crate) fn except_when_it_says(mut self, words: crate::relied_messages::Relied) -> Self {
        self.not_an_answer = Some(words);
        self
    }

    /// [`Self::except_when_it_says`] for a refusal no single phrase names —
    /// `said` reads stderr whole and, for a [`Self::traced`] command, what
    /// git recorded (a rebase stopped by a commit a hook turned down says
    /// only what it says after any stop; its trace has the hook's end).
    pub fn except_when(mut self, said: fn(&str, &Trace) -> bool) -> Self {
        self.not_an_answer_when = Some(said);
        self
    }

    /// Puts stdout under a failed row in the log too, ahead of stderr —
    /// for a command whose answer is half on stdout (a push's ref lines,
    /// its `pre-push` hook's words, which come before git's own `failed to
    /// push` on stderr). The rest keep stdout out: a read's is the data, and
    /// kept it would hold the whole of it. A commit needs none of it: git
    /// sends a commit hook's stdout to its own stderr (hook.c
    /// `stdout_to_stderr = 1`, 2.43), and only `pre-push` leaves the hook's
    /// stdout on git's — where a wrapped linter writes what it found.
    pub fn logs_stdout(mut self) -> Self {
        self.logs_stdout = true;
        self
    }

    /// Keeps git's trace of the programs it ran — every hook with how it
    /// ended, every other program with its arguments ([`GitOutput::trace`],
    /// [`Trace`]) — for a write whose refusal git's words do not name.
    ///
    /// A cost on every traced git, on Windows above all: git counts every
    /// process there for its `cmd_ancestry` event (`CreateToolhelp32Snapshot`,
    /// compat/win32/trace2_win32_process_info.c), whichever target the events
    /// go to, and no setting or variable turns that off (the cost:
    /// gitの扱い.md §日常性能への代金). Kept (user decision — ask before
    /// changing): git has no free way to name a hook's no. Reading a
    /// commit's exit 1 as one would rest on the gates (an empty
    /// message and the rest) and could not name a failed ssh signing program;
    /// GitHub Desktop, GitKraken and Sublime Merge name nothing and show the
    /// hook's raw output beside a `--no-verify` "commit anyway". Weighed again,
    /// the commit's trace is the one to drop: a `pre-push` no is an exit 1
    /// with no ref line, which nothing else tells from a remote not reached.
    pub fn traced(mut self) -> Self {
        self.traced = true;
        self
    }

    pub fn arg(mut self, arg: impl Into<OsString>) -> Self {
        self.args.push(arg.into());
        self
    }

    pub fn args<I, A>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = A>,
        A: Into<OsString>,
    {
        self.args.extend(args.into_iter().map(Into::into));
        self
    }

    pub fn cwd(mut self, dir: impl Into<PathBuf>) -> Self {
        self.cwd = Some(dir.into());
        self
    }

    pub fn env(mut self, key: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.env.push((key.into(), value.into()));
        self
    }

    /// Hands git `input` on stdin — for a command that reads it, named in
    /// its arguments (`commit --file=-`, `apply -`) or not
    /// (`fmt-merge-msg`), or one whose child reads the stdin git hands on (an
    /// interactive rebase's sequence editor) — and closes it after, so the
    /// reader reads its end. Every other command gets a closed stdin: nothing
    /// here answers a prompt.
    ///
    /// Sent while git's output is read, so neither waits on the other. A
    /// git that closes its end while the send is still under way answers as
    /// it ended where that is a no, and is a failure where it is a yes
    /// ([`super::GitExecutor`]'s `ended`) — an input small enough to sit in
    /// the pipe whole is sent whether git reads it or not. A send that fails
    /// ends the run with git never reading an end.
    pub fn input(mut self, input: impl Into<Input>) -> Self {
        self.input = Some(input.into());
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = TimeBudget::At(timeout);
        self
    }

    /// Removes the time budget; the command is bounded only by cancellation.
    pub fn no_timeout(mut self) -> Self {
        self.timeout = TimeBudget::Never;
        self
    }

    /// Tells the caller when git has printed nothing on stdout for `quiet` —
    /// from the spawn, or from the last thing it printed — and lets it run
    /// on. Told once a spawn — a run asked once more (`config_unread`) can be
    /// told again — to the hook `GitExecutor::run_streaming_watched` is
    /// handed; a run with no hook watches nothing. For a command with no
    /// time budget whose silence the screen has to answer for. The command
    /// log is not told: git has said nothing a row could show.
    pub fn silent_after(mut self, quiet: Duration) -> Self {
        self.silence = Some(quiet);
        self
    }

    /// Human-readable form for logs and error messages.
    pub(crate) fn describe(&self) -> String {
        let mut s = String::from("git");
        self.append_args(&mut s);
        s
    }

    pub(super) fn append_args(&self, out: &mut String) {
        for a in &self.args {
            out.push(' ');
            out.push_str(&shell_quote(&a.to_string_lossy()));
        }
    }
}

impl Default for GitCommand {
    fn default() -> Self {
        Self::new()
    }
}

/// `Clone` only for identical background reads sharing one run
/// (`super::slots`); nothing else copies output.
#[derive(Debug, Default, Clone)]
pub struct GitOutput {
    /// The command, as the command log spells it.
    pub command: String,
    /// Exit code; `-1` when the process was terminated by a signal.
    pub code: i32,
    /// Raw stdout. Empty for streaming runs (bytes went to the callback).
    pub stdout: Vec<u8>,
    /// Raw stderr, capped at an internal limit.
    pub stderr: Vec<u8>,
    /// What git recorded of the programs it ran, for a
    /// [`GitCommand::traced`] command; empty for the rest.
    pub trace: Trace,
}

impl GitOutput {
    pub fn stdout_utf8(&self) -> std::borrow::Cow<'_, str> {
        String::from_utf8_lossy(&self.stdout)
    }

    pub fn stderr_utf8(&self) -> std::borrow::Cow<'_, str> {
        String::from_utf8_lossy(&self.stderr)
    }

    /// The run as a failure. The one way a caller reading the code itself
    /// makes one: spelled by hand, the command finds no row in the log to
    /// send the reader to (`session::feed::CommandFeed::keep_row`).
    #[must_use]
    pub fn failed(&self) -> crate::error::GitError {
        crate::error::GitError::Failed {
            command: self.command.clone(),
            code: self.code,
            stderr: self.failure_message(),
        }
    }

    /// git's own explanation of a failure, unedited: stderr, else stdout —
    /// `git commit` with nothing to commit says so on stdout, exiting 1.
    /// Whole in the command log; what the notice bar says is the app's own
    /// sentence (デザイン規約 §答えの要らない報せ).
    pub fn failure_message(&self) -> String {
        let stderr = self.stderr_utf8().trim().to_string();
        if stderr.is_empty() {
            self.stdout_utf8().trim().to_string()
        } else {
            stderr
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every path once, in order, each run within the budget and none
    /// ending where its next path would still have fitted.
    #[test]
    fn paths_are_cut_by_the_length_of_the_command_line() {
        let paths: Vec<String> = (0..1000)
            .map(|i| format!("{}/{i}", "deep".repeat(i % 40)))
            .collect();

        let batches: Vec<&[String]> = path_batches(&paths).collect();

        assert_eq!(batches.concat(), paths);
        let bytes = |batch: &[String]| -> usize {
            batch.iter().map(|p| literal_pathspec(p).len() + 1).sum()
        };
        for (batch, next) in batches.iter().zip(&batches[1..]) {
            assert!(bytes(batch) <= PATH_BYTES);
            assert!(bytes(batch) + bytes(&next[..1]) > PATH_BYTES);
        }
        assert!(bytes(batches[batches.len() - 1]) <= PATH_BYTES);
    }

    #[test]
    fn a_path_past_the_budget_goes_alone_and_no_paths_is_no_batch() {
        let long = "x".repeat(PATH_BYTES + 1);
        let paths = ["a", long.as_str(), "b"];

        let batches: Vec<&[&str]> = path_batches(&paths).collect();

        assert_eq!(batches, [&["a"][..], &[long.as_str()][..], &["b"][..]]);
        assert_eq!(path_batches::<String>(&[]).count(), 0);
    }
}
