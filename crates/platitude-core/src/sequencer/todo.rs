//! The todo file's own format: the verbs git understands, the lines it
//! holds, and the step the screen composes into one of them.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TodoAction {
    Pick,
    /// Keep the commit, replace its message (needs [`RebaseStep::message`]).
    Reword,
    /// Stop after applying so the user can change the commit.
    Edit,
    /// Fold into the previous commit, combining the messages.
    Squash,
    /// Fold into the previous commit, keeping only its message.
    Fixup,
    /// Leave the commit out.
    Drop,
}

impl TodoAction {
    fn keyword(self) -> &'static str {
        match self {
            TodoAction::Pick | TodoAction::Reword => "pick",
            TodoAction::Edit => "edit",
            TodoAction::Squash => "squash",
            TodoAction::Fixup => "fixup",
            TodoAction::Drop => "drop",
        }
    }

    #[cfg(test)]
    pub(crate) fn from_keyword(word: &str) -> Option<Self> {
        match word {
            "p" | "pick" => Some(TodoAction::Pick),
            "r" | "reword" => Some(TodoAction::Reword),
            "e" | "edit" => Some(TodoAction::Edit),
            "s" | "squash" => Some(TodoAction::Squash),
            "f" | "fixup" => Some(TodoAction::Fixup),
            "d" | "drop" => Some(TodoAction::Drop),
            _ => None,
        }
    }
}

/// One commit in the plan, oldest first (git's todo order).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebaseStep {
    pub action: TodoAction,
    pub oid: String,
    pub subject: String,
    /// Replacement message; required for [`TodoAction::Reword`].
    pub message: Option<String>,
}

impl RebaseStep {
    pub fn pick(oid: impl Into<String>, subject: impl Into<String>) -> Self {
        Self {
            action: TodoAction::Pick,
            oid: oid.into(),
            subject: subject.into(),
            message: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TodoLine {
    Command {
        action: TodoAction,
        oid: String,
        subject: String,
    },
    /// `exec <command>`: run a shell command at this point in the replay.
    Exec { command: String },
}

pub fn render_todo(lines: &[TodoLine]) -> String {
    let mut out = String::new();
    for line in lines {
        match line {
            TodoLine::Command {
                action,
                oid,
                subject,
            } => {
                out.push_str(action.keyword());
                out.push(' ');
                out.push_str(oid);
                if !subject.is_empty() {
                    out.push(' ');
                    // A todo subject is a trailing comment to git; newlines
                    // in it would forge extra commands.
                    out.push_str(&subject.replace(['\n', '\r'], " "));
                }
                out.push('\n');
            }
            TodoLine::Exec { command } => {
                out.push_str("exec ");
                out.push_str(&command.replace(['\n', '\r'], " "));
                out.push('\n');
            }
        }
    }
    out
}

/// What a merge left behind: the todo to write, and git's commits the plan
/// has no line for ([`merge_todo`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergedTodo {
    pub text: String,
    /// git's command lines for commits the plan does not name: the branch
    /// gained them after the plan was made, and a todo written over git's
    /// would drop them, so the helper installs nothing
    /// ([`super::apply_plan`]). A plan names every commit of its range, a
    /// dropped one by its own `drop` line.
    pub strays: Vec<String>,
}

/// The plan, with the lines git wrote into its own todo carried over.
///
/// git decides which refs follow a rewrite (`update-ref` lines under a
/// person's own `rebase.updateRefs`); working the set out again here would
/// disagree with it exactly where it matters. On 2.51: one line per local
/// branch in the range, none for a tag or outside the range, and none for a
/// branch another worktree has out (a `# Ref … checked out at '<path>'`
/// comment instead).
/// So the plan's command lines are written and every other git line
/// travels with the commit it came after — a moved step takes its ref with
/// it, after a reword's `exec` (that exec rewrites HEAD). Comments go. A
/// commit the plan does not hold is a stray (`MergedTodo::strays`), and
/// the helper writes nothing over such a todo, so the lines git hung off
/// one go nowhere.
///
/// Matched on the id, which git abbreviates and the plan spells whole.
///
/// Both files are walked once: the range can be the whole history, and a
/// per-line scan is quadratic (ci/baseline の code-costs-windows-x64.md
/// §todo の突き合わせ).
pub fn merge_todo(plan: &str, generated: &str) -> MergedTodo {
    let mut trailers = Trailers::default();
    for line in generated.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match command_oid(line) {
            Some(oid) => trailers.open(oid, line),
            // Before the first command there is nothing for a line to
            // hang off, and git writes none there.
            None => trailers.hold(line),
        }
    }

    let mut text = String::new();
    // Held to the next command line: a reword's own `exec` follows its
    // `pick` in the plan, and it is that exec which leaves HEAD where the
    // ref should land.
    let mut pending: Vec<String> = Vec::new();
    for line in plan.lines() {
        if let Some(oid) = command_oid(line.trim()) {
            for held in pending.drain(..) {
                text.push_str(&held);
                text.push('\n');
            }
            pending = trailers.take(oid).unwrap_or_default();
        }
        text.push_str(line);
        text.push('\n');
    }
    for held in pending {
        text.push_str(&held);
        text.push('\n');
    }
    MergedTodo {
        text,
        strays: trailers.left_over(),
    }
}

/// git's own lines, kept under the commit each followed and looked up by
/// the plan's whole id. git abbreviates to one length per file, so a lookup
/// hashes the plan id's first `len` bytes; with several lengths the
/// earliest matching line wins, as a scan would.
#[derive(Default)]
struct Trailers {
    /// One entry per command line git wrote, in file order; `None` once
    /// the plan has taken it.
    held: Vec<Option<Vec<String>>>,
    /// Those command lines themselves, at the same places.
    commands: Vec<String>,
    /// The abbreviated id of each of those, to its place above.
    at: std::collections::HashMap<String, usize>,
    /// The lengths those ids come in, shortest first — one, in every file
    /// git writes.
    lengths: Vec<usize>,
}

impl Trailers {
    fn open(&mut self, oid: &str, line: &str) {
        self.at.insert(oid.to_string(), self.held.len());
        self.held.push(Some(Vec::new()));
        self.commands.push(line.to_string());
        if !self.lengths.contains(&oid.len()) {
            self.lengths.push(oid.len());
            self.lengths.sort_unstable();
        }
    }

    fn hold(&mut self, line: &str) {
        if let Some(Some(held)) = self.held.last_mut() {
            held.push(line.to_string());
        }
    }

    /// The lines git hung off `oid`, taken out so a second plan line
    /// naming the same commit cannot have them too.
    fn take(&mut self, oid: &str) -> Option<Vec<String>> {
        let at = self
            .lengths
            .iter()
            .filter_map(|len| self.at.get(oid.get(..*len)?))
            .min()?;
        self.held.get_mut(*at)?.take()
    }

    /// The commands the plan had no line for — a range that moved under it.
    fn left_over(self) -> Vec<String> {
        self.held
            .into_iter()
            .zip(self.commands)
            .filter_map(|(held, command)| held.is_some().then_some(command))
            .collect()
    }
}

/// The id of a todo command line, or `None` where the line is not one —
/// `update-ref`, `label`, `reset` and the rest carry no commit.
fn command_oid(line: &str) -> Option<&str> {
    let (word, rest) = line.split_once(char::is_whitespace)?;
    let names_a_commit = matches!(
        word,
        "p" | "pick"
            | "r"
            | "reword"
            | "e"
            | "edit"
            | "s"
            | "squash"
            | "f"
            | "fixup"
            | "d"
            | "drop"
    );
    if !names_a_commit {
        return None;
    }
    let oid = rest.split_whitespace().next()?;
    (!oid.is_empty()).then_some(oid)
}

/// Parses a todo file, skipping comments, blank lines and commands this
/// application does not model. Test-only: production only writes todos.
#[cfg(test)]
pub fn parse_todo(text: &str) -> Vec<TodoLine> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (word, rest) = match line.split_once(char::is_whitespace) {
            Some((w, r)) => (w, r.trim_start()),
            None => (line, ""),
        };
        if word == "x" || word == "exec" {
            out.push(TodoLine::Exec {
                command: rest.to_string(),
            });
            continue;
        }
        let Some(action) = TodoAction::from_keyword(word) else {
            continue;
        };
        let (oid, subject) = match rest.split_once(char::is_whitespace) {
            Some((o, s)) => (o, s.trim_start()),
            None => (rest, ""),
        };
        if oid.is_empty() {
            continue;
        }
        out.push(TodoLine::Command {
            action,
            oid: oid.to_string(),
            subject: subject.to_string(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{TodoAction, TodoLine, render_todo};

    fn line(action: TodoAction, oid: &str, subject: &str) -> TodoLine {
        TodoLine::Command {
            action,
            oid: oid.to_string(),
            subject: subject.to_string(),
        }
    }

    /// A commit left out is written as a `drop` line, never left out of the
    /// todo: a reader's `rebase.missingCommitsCheck` reads an omitted line
    /// as a mistake and a `drop` as the plan (what git then does with the
    /// setting is `integrate_integration::drop::periodic`'s). A reword is a
    /// `pick` — the message travels another way.
    #[test]
    fn every_action_is_spelled_and_a_drop_is_a_line_of_its_own() {
        let rendered = render_todo(&[
            line(TodoAction::Pick, "1111111", "one"),
            line(TodoAction::Drop, "2222222", "two"),
            line(TodoAction::Reword, "3333333", "three"),
            line(TodoAction::Squash, "4444444", "four"),
            line(TodoAction::Fixup, "5555555", "five"),
            line(TodoAction::Edit, "6666666", "six"),
            TodoLine::Exec {
                command: "true".to_string(),
            },
        ]);
        assert_eq!(
            rendered,
            "pick 1111111 one\ndrop 2222222 two\npick 3333333 three\nsquash 4444444 four\n\
             fixup 5555555 five\nedit 6666666 six\nexec true\n"
        );
    }

    /// A newline in a subject or a command would forge a line of its own.
    #[test]
    fn a_subject_or_command_with_a_newline_stays_one_line() {
        let rendered = render_todo(&[
            line(TodoAction::Pick, "1111111", "one\ndrop 2222222 two"),
            TodoLine::Exec {
                command: "true\r\nfalse".to_string(),
            },
        ]);
        assert_eq!(
            rendered,
            "pick 1111111 one drop 2222222 two\nexec true  false\n"
        );
    }
}
