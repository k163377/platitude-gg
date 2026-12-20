//! Handing resolution over to `git mergetool`: which tool git would
//! launch, what is installed to choose from, and the launch itself. A
//! built-in conflict editor is out of scope (実装計画.md §1 スコープ外「内蔵conflictエディタ」).

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::OnceCell;
use tokio_util::sync::CancellationToken;

use crate::config;
use crate::error::GitError;
use crate::process::{GitCommand, GitExecutor, literal_pathspec};

/// Keeps the tool's temporary files (`<file>_LOCAL_<pid>` …) out of the
/// working tree, where they would show as untracked until the tool closes.
/// `mergetool.keepBackup` is left alone: the `.orig` is the person's safety
/// net.
const MERGETOOL_ARGS: [&str; 2] = ["-c", "mergetool.writeToTemp=true"];

/// Launches the configured merge tool for `paths`, one at a time; git
/// stages each file the tool resolves.
///
/// The tool is resolved at launch, so a name shown earlier cannot be stale;
/// with none configured this refuses. Empty `paths` does nothing — bare
/// `git mergetool` walks every conflict while holding the write queue.
///
/// Runs until the person is done. The session runs it as a local write
/// (`Lane::Local`), on a token nothing cancels: closing the session leaves
/// it running, and quitting waits for the tool to close. The tool must not
/// need a terminal (vimdiff and its kind); a windowed tool or a script
/// that writes `$MERGED` both work. git does not trust a user-defined
/// `cmd` tool's exit code: it compares the file's mtime with the backup's,
/// so a tool closed without saving is a failure and the conflict markers
/// come back.
pub async fn mergetool(
    executor: &GitExecutor,
    workdir: &Path,
    paths: &[String],
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    if paths.is_empty() {
        return Ok(());
    }
    let Some(tool) = configured_tool(executor, workdir, cancel).await? else {
        return Err(GitError::Rejected {
            message: "no merge tool is configured: set merge.guitool or merge.tool".to_string(),
        });
    };
    executor
        .run(mergetool_command(workdir, &tool, paths), cancel)
        .await
        .map(drop)
}

/// The launch itself, as a command: `--gui` makes git resolve the tool as
/// [`configured_tool`] does (without it a lone `merge.guitool` is ignored).
/// `--tool` too: `--no-prompt` does not cover git's guessing path, which
/// asks on the closed stdin. Paced by the person in the tool
/// (`process::Pace`).
///
/// A function of its own so its test reads the line with `describe()`:
/// `mergetool` asks git for the tool first, so `refusing::git()` never
/// reaches the launch.
fn mergetool_command(workdir: &Path, tool: &str, paths: &[String]) -> GitCommand {
    GitCommand::new()
        .cwd(workdir)
        .args(MERGETOOL_ARGS)
        .args(["mergetool", "--gui", "--no-prompt"])
        .arg(format!("--tool={tool}"))
        .arg("--")
        .args(paths.iter().map(|p| literal_pathspec(p)))
        .no_timeout()
        .paced_elsewhere()
}

/// The merge tool git would launch (`merge.guitool`, else `merge.tool`).
/// `None` means none is configured and `mergetool` would fail.
pub async fn configured_tool(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Option<String>, GitError> {
    for key in ["merge.guitool", "merge.tool"] {
        let cmd = GitCommand::new()
            .cwd(workdir)
            .answers_by_code(1)
            .args(["config", "--get", key]);
        let out = executor.run_unchecked(cmd, cancel).await?;
        if out.code == 0 {
            let value = out.stdout_utf8().trim().to_string();
            if !value.is_empty() {
                return Ok(Some(value));
            }
        }
    }
    Ok(None)
}

/// [`available_tools`]' answer, read once per git: what is installed does
/// not change while the app is open, and the read takes seconds — but each
/// git lists the tools it knows, and the app can change gits.
/// Errors are not stored, so a timed-out read can be tried again.
static INSTALLED: Mutex<BTreeMap<OsString, Arc<OnceCell<Vec<String>>>>> =
    Mutex::new(BTreeMap::new());

/// Where the answer of the git at `program` stands, or is to.
fn installed_by(program: &OsStr) -> Arc<OnceCell<Vec<String>>> {
    Arc::clone(
        INSTALLED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(program.to_os_string())
            .or_default(),
    )
}

/// Merge tools git found installed and this app can launch. User-defined
/// tools are [`user_defined_tools`]'s.
///
/// Seconds on Windows (ci/baseline/code-costs-windows-x64.md): keep it off
/// the write queue, with nothing waiting on it.
///
/// Terminal tools are dropped (there is no terminal) — `--gui` does not
/// narrow `--tool-help` — by git's own prose marker; if that wording
/// changes this returns nothing, which falls back to the caller's text
/// field. `emerge` is lost too; typing it still works. Dropping too many
/// is the side to err on, since a dropped name can still be typed.
///
/// The pre-merge tests mock this (`mock_available_tools`, under
/// `#[mry::lock(conflict::available_tools)]`): the real read is a machine
/// inventory, seconds on its own and silent past `QUIET_BUDGET` under load.
/// The tests that read the real one are `periodic`
/// (`session_integration::merge_tools::periodic`,
/// `integrate_integration::mergetool::periodic`). mry copies what a mock
/// matches on, so the borrowed arguments are skipped.
#[mry::mry(skip_args(GitExecutor, Path, CancellationToken))]
pub async fn available_tools(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Vec<String>, GitError> {
    let read = installed_by(executor.program());
    let names = read
        .get_or_try_init(|| async {
            let cmd = GitCommand::new()
                .cwd(workdir)
                .args(["mergetool", "--tool-help"]);
            let out = executor.run(cmd, cancel).await?;
            Ok::<_, GitError>(parse_tool_help(&out.stdout_utf8()))
        })
        .await?;
    Ok(names.clone())
}

/// Names from the installed group of `git mergetool --tool-help`, keeping
/// only the ones git marks as windowed.
fn parse_tool_help(text: &str) -> Vec<String> {
    const GROUP: &str = "may be set to one of the following:";
    const WINDOWED: &str = "(requires a graphical session)";

    let mut names = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if !inside {
            inside = line.contains(GROUP);
            continue;
        }
        // Entries are indented by two tabs; anything shallower and not
        // blank (the user-defined heading, the next group) ends the list.
        let Some(entry) = line.strip_prefix("\t\t") else {
            if line.trim().is_empty() {
                continue;
            }
            break;
        };
        if !entry.contains(WINDOWED) {
            continue;
        }
        if let Some(name) = entry.split_whitespace().next() {
            names.push(name.to_string());
        }
    }
    names
}

/// Merge tools defined in config (`mergetool.<name>.cmd`), all offered: a
/// script that writes `$MERGED` needs neither window nor terminal.
pub async fn user_defined_tools(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Vec<String>, GitError> {
    let out = config::get_regexp(executor, workdir, r"^mergetool\..*\.cmd$", cancel).await?;
    // Only the key is read: a `cmd` with no value still names a tool.
    let mut names = Vec::new();
    for record in config::parse_z_records(&out) {
        let name = record
            .key()
            .trim()
            .strip_prefix("mergetool.")
            .and_then(|rest| rest.strip_suffix(".cmd"))
            .unwrap_or_default();
        if !name.is_empty() {
            names.push(name.to_string());
        }
    }
    Ok(names)
}

/// Records which merge tool to launch (global `merge.guitool`), or clears
/// the choice when `tool` is empty.
///
/// `guitool`, not `tool`: launches pass `--gui`, under which `guitool`
/// wins, so writing `tool` would do nothing for anyone who set `guitool`.
/// Clearing can leave `merge.tool` for [`configured_tool`] to report — it
/// is what git would launch.
pub async fn set_merge_tool(
    executor: &GitExecutor,
    workdir: &Path,
    tool: &str,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let tool = tool.trim();
    if tool.is_empty() {
        let cmd = GitCommand::new()
            .cwd(workdir)
            // Exit 5 is "nothing was set" — the same outcome as clearing.
            // Marked as 1, it would be a failed row, and closing the
            // settings card would throw the command panel up. A multi-valued
            // key also exits 5 and stays, so "gone" is not certain; the
            // refresh right after shows the real value.
            .answers_by_code(5)
            .args(["config", "--global", "--unset", "merge.guitool"]);
        let out = executor.run_unchecked(cmd, cancel).await?;
        return match out.code {
            0 | 5 => Ok(()),
            _ => Err(out.failed()),
        };
    }
    // No `--`: `git config <key> -- <value>` stores "--" as the value.
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["config", "--global", "merge.guitool", tool]);
    executor.run(cmd, cancel).await.map(drop)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{installed_by, mergetool_command, parse_tool_help};

    /// The launch names the tool `--gui` resolved, asks no question on the
    /// closed stdin and keeps the tool's scratch out of the working tree.
    /// Git alone reads these, so the command line is where they are pinned;
    /// what git does under them — the key `--gui` reaches, the scratch's
    /// place, staging what the tool resolved — is `mergetool::periodic`'s.
    #[test]
    fn the_launch_names_the_gui_tool_and_keeps_its_scratch_out_of_the_tree() {
        let described =
            mergetool_command(Path::new("repo"), "pgguitool", &["f.txt".to_string()]).describe();
        assert!(
            described.contains("-c mergetool.writeToTemp=true"),
            "{described}"
        );
        assert!(
            described.contains("mergetool --gui --no-prompt --tool=pgguitool --"),
            "{described}"
        );
    }

    /// Two gits list different tools, so one git's answer is never shown as
    /// another's, and each is read once.
    #[test]
    fn each_git_keeps_its_own_list_of_tools() {
        let one = installed_by("tool-list/one".as_ref());
        let same = installed_by("tool-list/one".as_ref());
        let other = installed_by("tool-list/other".as_ref());
        assert!(std::sync::Arc::ptr_eq(&one, &same));
        assert!(!std::sync::Arc::ptr_eq(&one, &other));
    }

    /// Real `git mergetool --tool-help` output (2.51.0.windows.1), cut down.
    /// The not-available group is indented like the installed one, so its
    /// heading is what has to stop the read.
    const TOOL_HELP: &str = "\
'git mergetool --tool=<tool>' may be set to one of the following:
\t\tvimdiff          Use Vim with a custom layout (see `git help mergetool`'s `BACKEND SPECIFIC HINTS` section)
\t\tvimdiff1         Use Vim with a 2 panes layout (LOCAL and REMOTE)
\t\tvscode           Use Visual Studio Code (requires a graphical session)

\tuser-defined:
\t\tmytool.cmd true

The following tools are valid, but not currently available:
\t\twinmerge         Use WinMerge (requires a graphical session)

Some of the tools listed above only work in a windowed
environment. If run in a terminal-only session, they will fail.
";

    #[test]
    fn tool_help_lists_only_what_is_installed_and_windowed() {
        // vimdiff is installed but draws in a terminal, winmerge is
        // windowed but not installed, mytool is read from config instead.
        assert_eq!(parse_tool_help(TOOL_HELP), vec!["vscode".to_string()]);
    }

    #[test]
    fn tool_help_without_a_user_defined_block_still_stops_at_the_next_group() {
        let text = TOOL_HELP.replace("\tuser-defined:\n\t\tmytool.cmd true\n", "");
        assert_eq!(parse_tool_help(&text), vec!["vscode".to_string()]);
    }

    #[test]
    fn tool_help_that_found_nothing_offers_nothing() {
        assert!(parse_tool_help("No suitable tool for 'git mergetool' found.").is_empty());
        assert!(parse_tool_help("").is_empty());
    }
}
