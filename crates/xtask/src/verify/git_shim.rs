//! The xtask process acting as Git on a verification run's PATH.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// Set on the app when `--old-git` asks for one: the version a copy of this
/// binary, standing on PATH under git's name, answers `--version` with.
pub(super) const SHIM_VERSION: &str = "_PGG_SHIM_GIT_VERSION";
/// The git that copy passes everything else to.
pub(super) const SHIM_REAL: &str = "_PGG_SHIM_REAL_GIT";
/// Set on the app when `--no-lfs` asks for it: the copy answers `git lfs`
/// as a git without Git LFS does, whatever this machine has.
pub(super) const SHIM_NO_LFS: &str = "_PGG_SHIM_NO_LFS";
/// Set on the app when `--other-git` asks for one: where a second git
/// stands, staged beside the pictures and **off** PATH.
pub(super) const OTHER_GIT: &str = "_PGG_OTHER_GIT";
/// Set on the app when `--slow-git` asks for one: the subcommand the copy
/// answers late, and by how much ([`Slow`]).
pub(super) const SHIM_SLOW: &str = "_PGG_SHIM_SLOW";

/// One subcommand of git answered late:
/// `<subcommand>:<ms>[:quiet][:head=<word>][:until=<station>]`, each part
/// at most once, in any order.
/// `quiet` leaves the subcommand alone while the worktree it is asked in
/// has a rebase under way — so a status read during a rebase lands at its
/// own pace and the one after it lands late, the order a verb completing on
/// the answer alone photographs by chance (`AutoActPlanVerbs`). `head=<word>`
/// answers late only while the subject of the commit `HEAD` stands on
/// holds `<word>`: the opening's reads land at their own pace, however
/// many it makes, and the ones behind the commit a verb makes with that
/// word are the ones that wait. `until=<station>` holds it no further
/// than the app's own way out: let go as soon as the app reaches
/// `<station>` by its trail (`super::wedge::reached`; the app writes it
/// only under a watchdog, `platitude_app::harness::deadline`, so a run with
/// none holds to the ceiling), `<ms>` being only the ceiling. A write held
/// past the run takes this: the app joins its writes on the way out
/// (`Hub::shutdown`, `writes-joining`), so one held by the clock alone
/// would hold the exit with it. The driver's let-go mark
/// (`Harness.letGitGo`, [`super::LET_GO_FILE`]) lets it go sooner, for a
/// verb whose subject is the held call landing with the window still up
/// once the run has seen what stands before it. The run has one mark, so
/// it lets every held call of the run go — the ones still to come too.
///
/// `walk` names the graph's walk alone — `log` with the `--date-order` the
/// session's walk asks for (`platitude_core::session::walk`), and no other
/// `log` the app runs (a commit's details, the amend check).
///
/// `version` names the version ask alone — `git --version`, which has no
/// subcommand (`platitude_core::version::detect`, the start-up gate's).
///
/// `<subcommand>` may go on with the words that follow it, space-separated
/// (`rev-list -1`): only a call whose subcommand is followed by those words
/// first answers late — one form of a subcommand the app runs in several,
/// a write's own read held while the polls' reads of the same subcommand
/// land at their own pace. `walk` and `version` take none.
pub(crate) struct Slow {
    pub(super) subcommand: String,
    /// The words the call goes on with right after the subcommand; empty
    /// for every call of it.
    pub(super) leading: Vec<String>,
    pub(super) ms: u64,
    pub(super) quiet: bool,
    pub(super) head: Option<String>,
    pub(super) until: Option<String>,
}

impl Slow {
    pub(crate) fn parse(asked: &str) -> Result<Slow, String> {
        let form = || {
            format!(
                "--slow-git takes <subcommand>:<ms>[:quiet][:head=<word>][:until=<station>]; got \
                 {asked:?}"
            )
        };
        let mut parts = asked.split(':');
        let mut call = parts.next().unwrap_or_default().split_whitespace();
        let subcommand = call.next().ok_or_else(form)?;
        let leading: Vec<String> = call.map(str::to_string).collect();
        if (subcommand == "walk" || subcommand == "version") && !leading.is_empty() {
            return Err(format!(
                "--slow-git: `{subcommand}` names one call whole, with no words after it; got \
                 {asked:?}"
            ));
        }
        let ms = parts
            .next()
            .and_then(|ms| ms.parse::<u64>().ok())
            .ok_or_else(form)?;
        let mut slow = Slow {
            subcommand: subcommand.to_string(),
            leading,
            ms,
            quiet: false,
            head: None,
            until: None,
        };
        for part in parts {
            let named = |key: &str| {
                part.strip_prefix(key)
                    .filter(|word| !word.is_empty())
                    .map(str::to_string)
            };
            let fresh = match (part, named("head="), named("until=")) {
                ("quiet", _, _) => !std::mem::replace(&mut slow.quiet, true),
                (_, Some(word), _) => slow.head.replace(word).is_none(),
                (_, None, Some(station)) => slow.until.replace(station).is_none(),
                _ => {
                    return Err(format!(
                        "--slow-git: a part after the ms is `quiet`, `head=<word>` or \
                         `until=<station>`; got {part:?}"
                    ));
                }
            };
            if !fresh {
                return Err(format!("--slow-git names {part:?} twice; got {asked:?}"));
            }
        }
        Ok(slow)
    }

    /// Holds this call: until the app's trail in `shot_dir` (the run's
    /// pictures, where the trail and the driver's mark stand) names the
    /// station or the driver has left its mark, where a station is given,
    /// no longer than the ceiling either way.
    fn hold(&self, shot_dir: &Path) {
        let ceiling = std::time::Duration::from_millis(self.ms);
        let Some(station) = &self.until else {
            // waits(timed): the one subcommand answers no sooner than asked (--slow-git) — the order
            // a slow read gives by chance, made the run's own; git's answer is the product's real time
            std::thread::sleep(ceiling);
            return;
        };
        // The trail is a file the app appends to, which announces nothing: looked at again until
        // it names the station. A run that never gets there is let through at the ceiling, and
        // the run's own watchdog is what names it.
        let mut wait = crate::wait::Wait::new(
            "the held git",
            crate::wait::Budget::whole(ceiling),
            crate::wait::LOOK_AGAIN,
        );
        while !super::wedge::reached(shot_dir, station)
            && !shot_dir.join(super::LET_GO_FILE).exists()
        {
            if wait.look_again(station).is_err() {
                return;
            }
        }
    }

    /// Whether this call of git is the one to answer late; `real` is the
    /// git behind this copy, which says what `HEAD` stands on.
    fn delays(&self, args: &[OsString], real: &std::ffi::OsStr) -> bool {
        if !self.names(args) {
            return false;
        }
        let repo = repository_of(args);
        if self.quiet && rebase_under_way(real, &repo) {
            return false;
        }
        self.head
            .as_deref()
            .is_none_or(|word| head_subject(real, &repo).contains(word))
    }

    /// Whether `args` is a call of the subcommand this answers late, going
    /// on with the [`Self::leading`] words.
    fn names(&self, args: &[OsString]) -> bool {
        if self.subcommand == "version" {
            return subcommand_at(args).is_none() && args.iter().any(|arg| arg == "--version");
        }
        let Some(at) = subcommand_at(args) else {
            return false;
        };
        let sub = &args[at];
        if self.subcommand == "walk" {
            return sub == "log" && args.iter().any(|arg| arg == "--date-order");
        }
        let after = &args[at + 1..];
        *sub == *self.subcommand
            && after.len() >= self.leading.len()
            && after
                .iter()
                .zip(&self.leading)
                .all(|(arg, word)| *arg == **word)
    }
}

/// What the git behind this copy answers `args` in `repo`, trimmed; none
/// where it cannot say.
fn asked(real: &std::ffi::OsStr, repo: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new(real)
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The subject of the commit `HEAD` stands on in `repo`, empty where git
/// cannot say (an unborn branch).
fn head_subject(real: &std::ffi::OsStr, repo: &Path) -> String {
    asked(real, repo, &["log", "-1", "--format=%s", "HEAD", "--"]).unwrap_or_default()
}

/// The repository a git call works in: `-C <dir>`, else the working
/// directory.
fn repository_of(args: &[OsString]) -> PathBuf {
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if arg == "-C"
            && let Some(dir) = it.next()
        {
            return PathBuf::from(dir);
        }
    }
    std::env::current_dir().unwrap_or_default()
}

/// Whether git has a rebase under way in the worktree `repo` is: the
/// directories it keeps one in, under that worktree's own git directory —
/// for a linked one not the `.git` in its folder, which is a file.
fn rebase_under_way(real: &std::ffi::OsStr, repo: &Path) -> bool {
    asked(real, repo, &["rev-parse", "--absolute-git-dir"]).is_some_and(|git_dir| {
        ["rebase-merge", "rebase-apply"]
            .iter()
            .any(|kept| Path::new(&git_dir).join(kept).is_dir())
    })
}

/// Stands in for git when this binary was copied onto a run's PATH under
/// git's name (`--old-git` / `--no-lfs` / `--slow-git`); `None` in every
/// other process, the xtask that set it up included. Only `--version`
/// (the old version), `lfs` (not there) and the one slow subcommand's
/// timing are answered here — the rest goes to the real git, so the app
/// sees a working install that is old, has no Git LFS, or answers late.
///
/// This binary because it is already built, and script work belongs in
/// xtask (CLAUDE.md §技術スタック).
pub fn git_shim() -> Option<ExitCode> {
    let version = std::env::var(SHIM_VERSION).ok();
    let no_lfs = std::env::var_os(SHIM_NO_LFS).is_some();
    let slow = std::env::var(SHIM_SLOW)
        .ok()
        .and_then(|asked| Slow::parse(&asked).ok());
    if version.is_none() && !no_lfs && slow.is_none() {
        return None;
    }
    let real = std::env::var_os(SHIM_REAL)?;
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if let Some(version) = version
        && args.iter().any(|a| a == "--version")
    {
        println!("git version {version}");
        return Some(ExitCode::SUCCESS);
    }
    // git's own words and code for a subcommand it cannot find.
    if no_lfs && subcommand(&args).is_some_and(|sub| sub == "lfs") {
        eprintln!("git: 'lfs' is not a git command. See 'git --help'.");
        return Some(ExitCode::from(1));
    }
    if let Some(slow) = slow
        && slow.delays(&args, &real)
    {
        let shot_dir = std::env::var_os("_PGG_SHOT_DIR")
            .map(PathBuf::from)
            .unwrap_or_default();
        slow.hold(&shot_dir);
    }
    // Stdio inherited: the app reads this output as git's.
    let status = Command::new(&real).args(&args).status();
    let code = match status {
        // 128 is git's own "fatal".
        Err(e) => {
            eprintln!("fatal: shim could not run {}: {e}", real.to_string_lossy());
            128
        }
        Ok(s) => s.code().unwrap_or(1),
    };
    Some(ExitCode::from(u8::try_from(code).unwrap_or(1)))
}

/// The subcommand git was asked to run: the first word after the global
/// options, two of which take the next word as their value (the app
/// leads every command with `-c <key>=<value>` pairs).
fn subcommand(args: &[OsString]) -> Option<&OsString> {
    subcommand_at(args).map(|at| &args[at])
}

/// Where [`subcommand`] stands in `args`.
fn subcommand_at(args: &[OsString]) -> Option<usize> {
    let mut it = args.iter().enumerate();
    while let Some((at, arg)) = it.next() {
        if arg == "-c" || arg == "-C" {
            it.next();
        } else if !arg.to_string_lossy().starts_with('-') {
            return Some(at);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::Slow;

    /// A call held until a station the app never reaches goes the moment
    /// the driver's mark is beside the pictures — not at its hour's
    /// ceiling, which the suite's budget would name first.
    #[test]
    fn a_hold_until_a_station_goes_once_the_let_go_mark_is_there() {
        let shots = crate::yard::Yard::new("slow-git-let-go");
        let slow = Slow::parse("push:3600000:until=writes-joining").expect("parses");
        let dir = shots.to_path_buf();
        let (done, held) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            slow.hold(&dir);
            let _sent = done.send(());
        });
        std::fs::write(shots.join(super::super::LET_GO_FILE), "").expect("the driver's mark");

        crate::wait::heard("the held git", "its release", &held);
    }

    #[test]
    fn a_hold_until_a_station_parses_alone_and_beside_a_head() {
        let slow = Slow::parse("add:3600000:until=writes-joining").expect("parses");
        assert_eq!(slow.subcommand, "add");
        assert_eq!(slow.until.as_deref(), Some("writes-joining"));
        assert!(slow.head.is_none() && !slow.quiet);
        let both = Slow::parse("walk:10:head=silent:until=writes-joining").expect("parses");
        assert_eq!(both.head.as_deref(), Some("silent"));
        assert_eq!(both.until.as_deref(), Some("writes-joining"));
        assert!(Slow::parse("add:10:until=").is_err(), "a station is named");
        assert!(
            Slow::parse("add:10:until=x:until=y").is_err(),
            "each part once"
        );
        assert!(Slow::parse("add:10:later").is_err(), "a part it knows");
    }

    /// The start-up gate's ask has no subcommand to name it by.
    #[test]
    fn version_names_the_version_ask_alone() {
        let call = |words: &[&str]| {
            words
                .iter()
                .map(std::ffi::OsString::from)
                .collect::<Vec<_>>()
        };
        let ask = Slow::parse("version:10").expect("parses");
        assert!(ask.names(&call(&["-c", "a=b", "--version"])));
        assert!(
            !ask.names(&call(&["version"])),
            "the subcommand is another call"
        );
        assert!(
            !ask.names(&call(&["lfs", "version"])),
            "and so is another subcommand's"
        );
        assert!(
            Slow::parse("version --build-options:10").is_err(),
            "no words after it"
        );
    }

    /// `quiet` in a linked worktree, whose rebase git keeps outside the
    /// folder: the one stopped there quiets its own calls, not those of the
    /// repository's own worktree.
    #[test]
    fn quiet_sees_a_rebase_in_a_linked_worktree() {
        let yard = crate::yard::Yard::new("slow-git-quiet");
        let own = yard.join("own");
        let linked = yard.join("linked");
        std::fs::create_dir(&own).expect("the repository's folder");
        let git = |dir: &std::path::Path, args: &[&str]| {
            std::process::Command::new("git")
                .arg("-C")
                .arg(dir)
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
                .args(["-c", "commit.gpgsign=false"])
                .args(args)
                .output()
                .expect("git runs")
        };
        for args in [
            ["init", "--quiet"].as_slice(),
            &["commit", "--quiet", "--allow-empty", "-m", "first"],
            &["commit", "--quiet", "--allow-empty", "-m", "second"],
            &["worktree", "add", "--quiet", "--detach", "../linked"],
        ] {
            let out = git(&own, args);
            assert!(out.status.success(), "git {args:?}: {out:?}");
        }
        let slow = Slow::parse("status:10:quiet").expect("parses");
        let late = |dir: &std::path::Path| {
            let call = ["-C".into(), dir.into(), "status".into()];
            slow.delays(&call, std::ffi::OsStr::new("git"))
        };
        assert!(late(&linked) && late(&own), "no rebase anywhere");

        let stopped = git(&linked, &["rebase", "--exec", "false", "HEAD~1"]);
        assert!(!late(&linked), "its own rebase, stopped: {stopped:?}");
        assert!(late(&own), "another worktree's rebase");
    }

    #[test]
    fn a_subcommand_named_with_the_words_after_it_holds_that_form_alone() {
        let call = |words: &[&str]| {
            words
                .iter()
                .map(std::ffi::OsString::from)
                .collect::<Vec<_>>()
        };
        let form = Slow::parse("rev-list -1:10").expect("parses");
        assert!(form.names(&call(&[
            "-c", "a=b", "-C", "repo", "rev-list", "-1", "abc", "--not", "HEAD"
        ])));
        assert!(
            !form.names(&call(&["-c", "a=b", "rev-list", "--max-count=1", "abc"])),
            "another form of the subcommand"
        );
        assert!(!form.names(&call(&["rev-list"])), "the words are there");
        assert!(
            !form.names(&call(&["rev-list", "abc", "-1"])),
            "right after the subcommand"
        );
        assert!(
            !form.names(&call(&["log", "-1"])),
            "and after that subcommand"
        );
        let bare = Slow::parse("rev-list:10").expect("parses");
        assert!(
            bare.names(&call(&["rev-list", "--count", "a..b"])),
            "the subcommand alone holds every form"
        );
        assert!(Slow::parse(" :10").is_err(), "a subcommand is named");
        assert!(
            Slow::parse("walk --all:10").is_err(),
            "the walk takes no words"
        );
    }
}
